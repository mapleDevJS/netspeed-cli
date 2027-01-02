// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! The interactive session's state machine: pure, no terminal or async involved.
//!
//! [`App::on_key`] is the single place key bindings are decided, so the whole key map in
//! issue #325 ("R run, Esc cancel a test or close help, ? help, Q quit. Ctrl+C cancels a
//! running test and quits when idle... Quitting during a test cancels it.") is covered by
//! unit tests in this file rather than by a PTY.

use std::time::{Duration, Instant};

/// A key press translated to what it means here, decoupled from crossterm so this whole
/// module is testable without a terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyKind {
    Run,
    Cancel,
    Help,
    Quit,
    /// Ctrl+C, read as a key event because raw mode stops the terminal from sending SIGINT.
    Interrupt,
    Other,
}

/// What the screen is showing.
pub(crate) enum Screen {
    /// Nothing has run yet, or the last run finished and was dismissed.
    Idle,
    /// A test is in flight; `handle` receives its live progress.
    Running {
        handle: crate::live::Handle,
        started: Instant,
        phase_started: Instant,
        last_phase: Option<crate::live::Phase>,
    },
    /// The most recent run ended, successfully or not.
    Finished(Outcome),
}

/// What a finished run produced.
pub(crate) enum Outcome {
    Report(Box<crate::orchestrator::InteractiveReport>),
    Failed(String),
}

/// What a key press asks the driver loop to do; [`App`] itself never starts a task,
/// aborts one, or exits, since none of that is testable as pure state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    None,
    StartRun,
    CancelRun,
    Quit,
}

pub(crate) struct App {
    screen: Screen,
    help: bool,
}

impl App {
    pub(crate) fn new() -> Self {
        Self {
            screen: Screen::Idle,
            help: false,
        }
    }

    pub(crate) fn screen(&self) -> &Screen {
        &self.screen
    }

    pub(crate) fn help_open(&self) -> bool {
        self.help
    }

    /// Decide what a key press means for the current screen. Help, when open, absorbs
    /// every key but the ones that close it or quit.
    pub(crate) fn on_key(&mut self, key: KeyKind) -> Action {
        if self.help {
            return match key {
                KeyKind::Help | KeyKind::Cancel => {
                    self.help = false;
                    Action::None
                }
                KeyKind::Quit | KeyKind::Interrupt => Action::Quit,
                _ => Action::None,
            };
        }
        match key {
            KeyKind::Help => {
                self.help = true;
                Action::None
            }
            KeyKind::Interrupt => Action::Quit,
            _ => match (&self.screen, key) {
                (Screen::Idle, KeyKind::Run) => Action::StartRun,
                (Screen::Idle, KeyKind::Quit) => Action::Quit,
                (Screen::Running { .. }, KeyKind::Cancel) => Action::CancelRun,
                (Screen::Running { .. }, KeyKind::Quit) => Action::Quit,
                (Screen::Finished(_), KeyKind::Run) => Action::StartRun,
                (Screen::Finished(_), KeyKind::Quit) => Action::Quit,
                _ => Action::None,
            },
        }
    }

    /// Move to `Running`, called once the driver has a fresh [`crate::live::Handle`] ready
    /// after an [`Action::StartRun`].
    pub(crate) fn begin_running(&mut self, handle: crate::live::Handle) {
        let now = Instant::now();
        self.screen = Screen::Running {
            handle,
            started: now,
            phase_started: now,
            last_phase: None,
        };
    }

    /// Move back to `Idle`, called after the driver aborts a running test.
    pub(crate) fn cancel(&mut self) {
        self.screen = Screen::Idle;
    }

    /// Move to `Finished`, called once the driver's run task has completed.
    pub(crate) fn finish(&mut self, outcome: Outcome) {
        self.screen = Screen::Finished(outcome);
    }

    /// While running, track the current phase and reset its clock when it changes, the
    /// same way the one-shot live display does. Returns `(elapsed, phase_elapsed)` to
    /// render with, or `None` outside `Running`. Call once per redraw, before drawing.
    pub(crate) fn tick_running(&mut self) -> Option<(Duration, Duration)> {
        let Screen::Running {
            handle,
            started,
            phase_started,
            last_phase,
        } = &mut self.screen
        else {
            return None;
        };
        let phase = crate::live::current_phase(handle);
        if *last_phase != Some(phase) {
            *phase_started = Instant::now();
            *last_phase = Some(phase);
        }
        Some((started.elapsed(), phase_started.elapsed()))
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary() -> crate::formatter::dashboard::Summary {
        crate::formatter::dashboard::Summary {
            dl_mbps: 0.0,
            dl_peak_mbps: 0.0,
            dl_bytes: 0,
            dl_duration: 0.0,
            ul_mbps: 0.0,
            ul_peak_mbps: 0.0,
            ul_bytes: 0,
            ul_duration: 0.0,
            elapsed: Duration::ZERO,
            profile: crate::profiles::UserProfile::default(),
            theme: crate::theme::Theme::Monochrome,
            bytes: false,
            skipped: crate::formatter::SkipState::default(),
        }
    }

    fn finished_report() -> Outcome {
        Outcome::Report(Box::new(crate::orchestrator::InteractiveReport {
            result: crate::types::TestResult::default(),
            summary: summary(),
            comparison: None,
        }))
    }

    #[test]
    fn idle_run_key_starts_a_run_and_quit_key_quits() {
        let mut app = App::new();
        assert_eq!(app.on_key(KeyKind::Run), Action::StartRun);
        assert_eq!(app.on_key(KeyKind::Quit), Action::Quit);
        assert_eq!(app.on_key(KeyKind::Cancel), Action::None);
        assert_eq!(app.on_key(KeyKind::Other), Action::None);
    }

    #[test]
    fn running_esc_cancels_but_does_not_quit() {
        let mut app = App::new();
        app.begin_running(crate::live::Handle::new());
        assert_eq!(app.on_key(KeyKind::Cancel), Action::CancelRun);
        assert_eq!(app.on_key(KeyKind::Run), Action::None, "no concurrent run");
    }

    #[test]
    fn running_q_and_ctrl_c_both_quit_so_quitting_mid_test_cancels_it() {
        let mut app = App::new();
        app.begin_running(crate::live::Handle::new());
        assert_eq!(app.on_key(KeyKind::Quit), Action::Quit);

        let mut app = App::new();
        app.begin_running(crate::live::Handle::new());
        assert_eq!(app.on_key(KeyKind::Interrupt), Action::Quit);
    }

    #[test]
    fn ctrl_c_quits_when_idle_too() {
        let mut app = App::new();
        assert_eq!(app.on_key(KeyKind::Interrupt), Action::Quit);
    }

    #[test]
    fn cancel_returns_to_idle_and_a_rerun_is_then_possible() {
        let mut app = App::new();
        app.begin_running(crate::live::Handle::new());
        assert_eq!(app.on_key(KeyKind::Cancel), Action::CancelRun);
        app.cancel();
        assert!(matches!(app.screen(), Screen::Idle));
        assert_eq!(app.on_key(KeyKind::Run), Action::StartRun);
    }

    #[test]
    fn finished_run_key_reruns_without_needing_to_dismiss_first() {
        let mut app = App::new();
        app.finish(finished_report());
        assert_eq!(app.on_key(KeyKind::Run), Action::StartRun);
        assert_eq!(app.on_key(KeyKind::Quit), Action::Quit);
        assert_eq!(app.on_key(KeyKind::Cancel), Action::None);
    }

    #[test]
    fn a_failed_run_is_a_distinct_finished_outcome_and_still_allows_a_rerun() {
        let mut app = App::new();
        app.finish(Outcome::Failed("no server reachable".into()));
        assert!(matches!(
            app.screen(),
            Screen::Finished(Outcome::Failed(reason)) if reason == "no server reachable"
        ));
        assert_eq!(app.on_key(KeyKind::Run), Action::StartRun);
    }

    #[test]
    fn help_opens_and_absorbs_keys_other_than_close_or_quit() {
        let mut app = App::new();
        assert_eq!(app.on_key(KeyKind::Help), Action::None);
        assert!(app.help_open());
        // Run is swallowed while help is open, even from Idle.
        assert_eq!(app.on_key(KeyKind::Run), Action::None);
        assert!(matches!(app.screen(), Screen::Idle));
    }

    #[test]
    fn help_closes_with_either_help_or_cancel_key() {
        let mut app = App::new();
        app.on_key(KeyKind::Help);
        assert_eq!(app.on_key(KeyKind::Help), Action::None);
        assert!(!app.help_open());

        app.on_key(KeyKind::Help);
        assert_eq!(app.on_key(KeyKind::Cancel), Action::None);
        assert!(!app.help_open());
    }

    #[test]
    fn help_still_lets_quit_and_ctrl_c_through() {
        let mut app = App::new();
        app.on_key(KeyKind::Help);
        assert_eq!(app.on_key(KeyKind::Quit), Action::Quit);

        let mut app = App::new();
        app.on_key(KeyKind::Help);
        assert_eq!(app.on_key(KeyKind::Interrupt), Action::Quit);
    }

    #[test]
    fn help_can_open_while_a_test_is_running_without_disturbing_it() {
        let mut app = App::new();
        app.begin_running(crate::live::Handle::new());
        assert_eq!(app.on_key(KeyKind::Help), Action::None);
        assert!(app.help_open());
        assert!(matches!(app.screen(), Screen::Running { .. }));
        assert_eq!(
            app.on_key(KeyKind::Cancel),
            Action::None,
            "closes help first"
        );
        assert!(!app.help_open());
        assert!(
            matches!(app.screen(), Screen::Running { .. }),
            "run unaffected"
        );
    }

    #[test]
    fn tick_running_is_none_outside_running_and_some_inside() {
        let mut app = App::new();
        assert!(app.tick_running().is_none());
        app.begin_running(crate::live::Handle::new());
        assert!(app.tick_running().is_some());
        app.cancel();
        assert!(app.tick_running().is_none());
    }

    #[test]
    fn tick_running_resets_the_phase_clock_only_when_the_phase_changes() {
        let mut app = App::new();
        let handle = crate::live::Handle::new();
        app.begin_running(handle.clone());
        let (_, first_phase_elapsed) = app.tick_running().unwrap();
        std::thread::sleep(Duration::from_millis(5));
        let (_, same_phase_elapsed) = app.tick_running().unwrap();
        assert!(same_phase_elapsed >= first_phase_elapsed);

        handle.phase(crate::live::Phase::MeasuringLatency);
        let (_, after_phase_change) = app.tick_running().unwrap();
        assert!(after_phase_change < same_phase_elapsed);
    }
}
