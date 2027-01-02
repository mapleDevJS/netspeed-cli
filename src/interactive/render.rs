// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Drawing the interactive session: a plain-text body reused from the one-shot live
//! display and card report, a one-line footer of the keys available now, and a help
//! overlay. Below 80x24 the whole frame is replaced by a message asking to enlarge the
//! terminal; a running test is unaffected by that, since only the view changes.

use super::app::{App, Outcome, Screen};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, Clear, Paragraph, Wrap};
use std::time::Duration;

/// Below this width or height, #325 asks the user to enlarge the window instead of
/// drawing the session; a running test keeps running regardless.
const MIN_WIDTH: u16 = 80;
const MIN_HEIGHT: u16 = 24;

const ENLARGE_MESSAGE: &str = "\n  Enlarge the terminal to at least 80x24 to use the interactive session.\n  A running test keeps going in the background.\n";

const IDLE_MESSAGE: &str = "\n  Press R to run a test.\n";

const HELP_TEXT: &str = "\n  R      Run a test\n  Esc    Cancel a running test, or close this help\n  ?      Toggle this help\n  Q      Quit (Ctrl+C also cancels a running test and quits)\n\n  Quitting while a test is running cancels it first.\n";

pub(crate) fn draw(
    frame: &mut Frame<'_>,
    app: &App,
    bytes: bool,
    no_color: bool,
    running: Option<(Duration, Duration)>,
) {
    let area = frame.area();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        frame.render_widget(
            Paragraph::new(ENLARGE_MESSAGE).wrap(Wrap { trim: false }),
            area,
        );
        return;
    }

    let chunks = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).split(area);
    let body = body_text(app, running, chunks[0].width, chunks[0].height, bytes);
    frame.render_widget(Paragraph::new(body), chunks[0]);

    let footer_style = if no_color {
        Style::default()
    } else {
        Style::default().add_modifier(Modifier::DIM)
    };
    frame.render_widget(
        Paragraph::new(footer_text(app)).style(footer_style),
        chunks[1],
    );

    if app.help_open() {
        let popup = centered_rect(70, 60, area);
        frame.render_widget(Clear, popup);
        frame.render_widget(
            Paragraph::new(HELP_TEXT)
                .wrap(Wrap { trim: false })
                .block(Block::bordered().title(" Help ")),
            popup,
        );
    }
}

/// The main content, reusing the same pure renderers the one-shot run uses: the live
/// display's frame builder while running, and the card report once finished, so the
/// interactive session never re-derives card or progress layout rules. Forces the
/// monochrome palette so the returned text carries no ANSI escapes ratatui cannot parse;
/// ratatui applies its own minimal chrome styling around this plain text instead (see
/// docs/terminal-ui-verification.md).
fn body_text(
    app: &App,
    running: Option<(Duration, Duration)>,
    w: u16,
    h: u16,
    bytes: bool,
) -> String {
    match app.screen() {
        Screen::Idle => IDLE_MESSAGE.to_string(),
        Screen::Running { handle, .. } => {
            let (elapsed, phase_elapsed) = running.unwrap_or_default();
            crate::live::render_frame(handle, w, h, elapsed, phase_elapsed, bytes).join("\n")
        }
        Screen::Finished(Outcome::Report(report)) => {
            let mut summary = report.summary.clone();
            summary.theme = crate::theme::Theme::Monochrome;
            crate::formatter::cards::render(
                &report.result,
                &summary,
                report.comparison.as_ref(),
                w as usize,
                h as usize,
            )
        }
        Screen::Finished(Outcome::Failed(reason)) => {
            format!("\n  Test failed: {reason}\n\n  Press R to try again.\n")
        }
    }
}

/// The keys available right now; "available keys are always visible" (#325).
fn footer_text(app: &App) -> &'static str {
    if app.help_open() {
        return "  Esc/?  Close help    Q  Quit";
    }
    match app.screen() {
        Screen::Idle => "  R  Run    ?  Help    Q  Quit",
        Screen::Running { .. } => "  Esc  Cancel    ?  Help    Q  Quit",
        Screen::Finished(_) => "  R  Rerun    ?  Help    Q  Quit",
    }
}

/// A centered rectangle covering `percent_x` x `percent_y` of `area`, for the help popup.
fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::vertical([
        Constraint::Percentage((100 - percent_y) / 2),
        Constraint::Percentage(percent_y),
        Constraint::Percentage((100 - percent_y) / 2),
    ])
    .split(area);
    Layout::horizontal([
        Constraint::Percentage((100 - percent_x) / 2),
        Constraint::Percentage(percent_x),
        Constraint::Percentage((100 - percent_x) / 2),
    ])
    .split(vertical[1])[1]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interactive::app::KeyKind;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn rendered(
        app: &App,
        width: u16,
        height: u16,
        running: Option<(Duration, Duration)>,
    ) -> String {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| draw(f, app, false, true, running))
            .unwrap();
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>()
    }

    #[test]
    fn below_minimum_size_shows_the_enlarge_message_instead_of_the_session() {
        let app = App::new();
        let text = rendered(&app, 79, 24, None);
        assert!(text.contains("Enlarge"), "{text}");
        let text = rendered(&app, 80, 23, None);
        assert!(text.contains("Enlarge"), "{text}");
    }

    #[test]
    fn at_minimum_size_the_idle_message_and_footer_show() {
        let app = App::new();
        let text = rendered(&app, 80, 24, None);
        assert!(text.contains("Press R to run a test"), "{text}");
        assert!(text.contains("Run") && text.contains("Help") && text.contains("Quit"));
    }

    #[test]
    fn running_view_shows_live_progress_text() {
        let mut app = App::new();
        app.begin_running(crate::live::Handle::new());
        let text = rendered(
            &app,
            100,
            30,
            Some((Duration::from_secs(1), Duration::from_secs(1))),
        );
        assert!(text.contains("Cancel"), "{text}");
    }

    #[test]
    fn help_overlay_lists_every_key() {
        let mut app = App::new();
        app.on_key(KeyKind::Help);
        let text = rendered(&app, 100, 30, None);
        assert!(text.contains("Run a test"), "{text}");
        assert!(text.contains("Cancel a running test"), "{text}");
        assert!(text.contains("Toggle this help"), "{text}");
        assert!(text.contains("Quit"), "{text}");
    }

    #[test]
    fn failed_outcome_shows_the_reason() {
        let mut app = App::new();
        app.finish(crate::interactive::app::Outcome::Failed(
            "no server reachable".into(),
        ));
        let text = rendered(&app, 100, 30, None);
        assert!(text.contains("no server reachable"), "{text}");
        assert!(text.contains("Rerun"), "{text}");
    }
}
