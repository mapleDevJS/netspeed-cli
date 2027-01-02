// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! The interactive session (`--interactive`, #325): a full-screen Ratatui view in which
//! `R` runs a test, watched live, then rerun or cancelled from the keyboard. See
//! `docs/adr/0001-opt-in-interactive-session.md` for why this exists next to the one-shot
//! run and its own live display, and `docs/terminal-ui-verification.md` for the rendering
//! rules it reuses from both.
//!
//! - `app` — the pure key-handling state machine, unit-tested without a terminal.
//! - `render` — drawing, built on the one-shot live display and card report.
//! - `terminal` — entering and restoring raw mode and the alternate screen.

mod app;
mod render;
mod terminal;

use crate::bin_errors::exit_codes;
use crate::error::Error;
use crate::orchestrator::Orchestrator;
use app::{Action, App, Outcome};
use std::time::Duration;

/// Refuse `--interactive` when the terminal cannot support it: this is the "terminal
/// cannot support full-screen use" half of #325's configuration-error refusal (the other
/// half — `--quiet`, `--list`, `--history`, `--share`, a machine-readable format — is
/// `check_interactive_rules` in `config::resolve`, checked before a run is even attempted).
///
/// # Errors
///
/// Returns an [`Error`] (mapped to the configuration exit code by the caller) when input
/// or output is not a terminal, or the terminal cannot report its own size.
pub fn check_capable() -> Result<(), Error> {
    use std::io::IsTerminal;
    check_capable_with(
        std::io::stdin().is_terminal(),
        std::io::stdout().is_terminal(),
        std::env::var("TERM").ok().as_deref(),
        terminal_size::terminal_size(),
    )
}

fn check_capable_with(
    stdin_is_terminal: bool,
    stdout_is_terminal: bool,
    term: Option<&str>,
    size: Option<(terminal_size::Width, terminal_size::Height)>,
) -> Result<(), Error> {
    if !stdin_is_terminal || !stdout_is_terminal {
        return Err(Error::context(
            "--interactive needs a terminal on both input and output",
        ));
    }
    if term == Some("dumb") {
        return Err(Error::context(
            "--interactive cannot run on a terminal that reports TERM=dumb",
        ));
    }
    if size.is_none() {
        return Err(Error::context(
            "--interactive needs a terminal that reports its own size",
        ));
    }
    Ok(())
}

/// A translated input event.
enum Signal {
    Key(app::KeyKind),
    /// Something else happened (a resize, a mouse event, focus change, …): no state
    /// change, but still worth waking the loop to redraw right away.
    Redraw,
}

/// Run the interactive session until the user quits or the process is asked to terminate.
/// Returns the process exit code.
pub async fn run(orchestrator: Orchestrator) -> i32 {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Signal>();
    spawn_input_thread(tx);
    // Registered synchronously, before anything is awaited: `tokio::signal::unix::signal`
    // installs the handler immediately, but a future only does so once the runtime first
    // polls it, which a spawned task cannot guarantee happens before a termination signal
    // that arrives right after start-up.
    let mut terminate = TerminateSignal::install();

    let mut guard = match terminal::Guard::enter() {
        Ok(guard) => guard,
        Err(e) => {
            eprintln!("Could not start the interactive session: {e}");
            return exit_codes::GENERAL_ERROR;
        }
    };

    let orchestrator = std::sync::Arc::new(orchestrator);
    let bytes = orchestrator.config().bytes();
    let no_color = crate::terminal::no_color()
        || orchestrator.config().theme() == crate::theme::Theme::Monochrome;
    let tick = if crate::terminal::no_animation() {
        Duration::from_millis(1000)
    } else {
        Duration::from_millis(100)
    };
    let mut interval = tokio::time::interval(tick);

    let mut app = App::new();
    let mut run_task: Option<tokio::task::JoinHandle<Result<crate::types::TestResult, Error>>> =
        None;
    let mut exit_code = exit_codes::SUCCESS;

    'session: loop {
        let running = app.tick_running();
        if let Err(e) = guard
            .terminal
            .draw(|frame| render::draw(frame, &app, bytes, no_color, running))
        {
            eprintln!("Could not draw the interactive session: {e}");
            exit_code = exit_codes::GENERAL_ERROR;
            break 'session;
        }

        tokio::select! {
            _ = interval.tick() => {}
            () = terminate.recv() => {
                if let Some(task) = run_task.take() {
                    task.abort();
                }
                exit_code = exit_codes::TERMINATED;
                break 'session;
            }
            Some(signal) = rx.recv() => match signal {
                Signal::Redraw => {}
                Signal::Key(key) => match app.on_key(key) {
                    Action::None => {}
                    Action::StartRun => {
                        let handle = crate::live::Handle::new();
                        app.begin_running(handle.clone());
                        let orch = std::sync::Arc::clone(&orchestrator);
                        run_task = Some(tokio::spawn(async move { orch.run_interactive(handle).await }));
                    }
                    Action::CancelRun => {
                        if let Some(task) = run_task.take() {
                            task.abort();
                        }
                        app.cancel();
                    }
                    Action::Quit => {
                        if let Some(task) = run_task.take() {
                            task.abort();
                        }
                        break 'session;
                    }
                },
            },
            result = wait_for(&mut run_task), if run_task.is_some() => {
                run_task = None;
                match result {
                    Ok(Ok(_result)) => match orchestrator.take_interactive_report() {
                        Some(report) => app.finish(Outcome::Report(Box::new(report))),
                        None => app.finish(Outcome::Failed(
                            "the test completed without producing a report".into(),
                        )),
                    },
                    Ok(Err(e)) => app.finish(Outcome::Failed(e.to_string())),
                    Err(join_error) => {
                        if !join_error.is_cancelled() {
                            app.finish(Outcome::Failed(format!("internal error: {join_error}")));
                        }
                    }
                }
            }
        }
    }

    drop(guard);
    exit_code
}

/// Awaits the in-flight run task. A plain `async {}` block so `tokio::select!`'s `if
/// run_task.is_some()` guard can skip polling it while there is nothing to await.
async fn wait_for(
    run_task: &mut Option<tokio::task::JoinHandle<Result<crate::types::TestResult, Error>>>,
) -> Result<Result<crate::types::TestResult, Error>, tokio::task::JoinError> {
    run_task
        .as_mut()
        .expect("guarded by run_task.is_some()")
        .await
}

/// Translate a crossterm key event into what it means here (see [`app::KeyKind`]); `None`
/// for anything that is not a key press (a release, repeat, or a non-key event).
fn as_key(event: ratatui::crossterm::event::Event) -> Option<app::KeyKind> {
    use ratatui::crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};
    let Event::Key(key) = event else {
        return None;
    };
    if key.kind != KeyEventKind::Press {
        return None;
    }
    if key.modifiers.contains(KeyModifiers::CONTROL)
        && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('C'))
    {
        return Some(app::KeyKind::Interrupt);
    }
    Some(match key.code {
        KeyCode::Char('r' | 'R') => app::KeyKind::Run,
        KeyCode::Esc => app::KeyKind::Cancel,
        KeyCode::Char('?') => app::KeyKind::Help,
        KeyCode::Char('q' | 'Q') => app::KeyKind::Quit,
        _ => app::KeyKind::Other,
    })
}

/// Reads terminal events on a dedicated thread (crossterm's are blocking) and forwards
/// them as [`Signal`]s. Left running until the process exits: nothing needs to join it,
/// since the interactive session always ends the process right after [`run`] returns.
fn spawn_input_thread(tx: tokio::sync::mpsc::UnboundedSender<Signal>) {
    let spawned = std::thread::Builder::new()
        .name("netspeed-interactive-input".into())
        .spawn(move || {
            loop {
                match ratatui::crossterm::event::poll(Duration::from_millis(50)) {
                    Ok(true) => {
                        let Ok(event) = ratatui::crossterm::event::read() else {
                            break;
                        };
                        let signal = match as_key(event) {
                            Some(key) => Signal::Key(key),
                            None => Signal::Redraw,
                        };
                        if tx.send(signal).is_err() {
                            break;
                        }
                    }
                    Ok(false) => {}
                    Err(_) => break,
                }
            }
        });
    if let Err(e) = spawned {
        eprintln!("Could not start reading interactive input: {e}");
    }
}

/// A termination signal, polled from the same `tokio::select!` that handles `Q`, so the
/// terminal is restored through the same `Drop` instead of a separate shutdown path.
/// There is no portable termination signal on Windows, so `recv` never resolves there.
#[cfg(unix)]
struct TerminateSignal(Option<tokio::signal::unix::Signal>);

#[cfg(unix)]
impl TerminateSignal {
    /// Registers the handler immediately (not lazily, on first poll): see [`run`]'s call
    /// site for why that matters.
    fn install() -> Self {
        Self(tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).ok())
    }

    async fn recv(&mut self) {
        match &mut self.0 {
            Some(signal) => {
                signal.recv().await;
            }
            None => std::future::pending().await,
        }
    }
}

#[cfg(not(unix))]
struct TerminateSignal;

#[cfg(not(unix))]
impl TerminateSignal {
    fn install() -> Self {
        Self
    }

    async fn recv(&mut self) {
        std::future::pending().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

    fn press(code: KeyCode, modifiers: KeyModifiers) -> Event {
        Event::Key(KeyEvent::new_with_kind(
            code,
            modifiers,
            KeyEventKind::Press,
        ))
    }

    #[test]
    fn as_key_maps_every_bound_key_case_insensitively() {
        assert_eq!(
            as_key(press(KeyCode::Char('r'), KeyModifiers::NONE)),
            Some(app::KeyKind::Run)
        );
        assert_eq!(
            as_key(press(KeyCode::Char('R'), KeyModifiers::NONE)),
            Some(app::KeyKind::Run)
        );
        assert_eq!(
            as_key(press(KeyCode::Esc, KeyModifiers::NONE)),
            Some(app::KeyKind::Cancel)
        );
        assert_eq!(
            as_key(press(KeyCode::Char('?'), KeyModifiers::NONE)),
            Some(app::KeyKind::Help)
        );
        assert_eq!(
            as_key(press(KeyCode::Char('q'), KeyModifiers::NONE)),
            Some(app::KeyKind::Quit)
        );
        assert_eq!(
            as_key(press(KeyCode::Char('x'), KeyModifiers::NONE)),
            Some(app::KeyKind::Other)
        );
    }

    #[test]
    fn as_key_reads_ctrl_c_as_interrupt_not_plain_c() {
        assert_eq!(
            as_key(press(KeyCode::Char('c'), KeyModifiers::CONTROL)),
            Some(app::KeyKind::Interrupt)
        );
        assert_eq!(
            as_key(press(KeyCode::Char('c'), KeyModifiers::NONE)),
            Some(app::KeyKind::Other)
        );
    }

    #[test]
    fn as_key_ignores_key_release_and_repeat_and_non_key_events() {
        let release = Event::Key(KeyEvent::new_with_kind(
            KeyCode::Char('r'),
            KeyModifiers::NONE,
            KeyEventKind::Release,
        ));
        assert_eq!(as_key(release), None);
        assert_eq!(as_key(Event::Resize(80, 24)), None);
        assert_eq!(as_key(Event::FocusGained), None);
    }

    fn size() -> Option<(terminal_size::Width, terminal_size::Height)> {
        Some((terminal_size::Width(80), terminal_size::Height(24)))
    }

    #[test]
    fn check_capable_refuses_without_a_terminal_on_either_stream() {
        assert!(check_capable_with(false, true, Some("xterm"), size()).is_err());
        assert!(check_capable_with(true, false, Some("xterm"), size()).is_err());
    }

    #[test]
    fn check_capable_refuses_a_dumb_terminal_and_one_that_cannot_report_its_size() {
        assert!(check_capable_with(true, true, Some("dumb"), size()).is_err());
        assert!(check_capable_with(true, true, Some("xterm"), None).is_err());
    }

    #[test]
    fn check_capable_accepts_an_ordinary_terminal() {
        assert!(check_capable_with(true, true, Some("xterm-256color"), size()).is_ok());
    }

    #[test]
    fn check_capable_errors_map_to_the_configuration_exit_code() {
        let error = check_capable_with(false, true, None, None).unwrap_err();
        assert!(crate::bin_errors::is_config_error(&error), "{error}");
    }
}
