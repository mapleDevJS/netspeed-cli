// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Shared bordered-card rendering, used by the card report (`cards.rs`) and the
//! live display (`live.rs`): a title, an optional direction, an optional grade,
//! and a body of value/state lines.

use owo_colors::{OwoColorize, XtermColors};

use crate::grades::LetterGrade;
use crate::terminal;
use crate::theme::{Colors, Theme};

/// Narrowest card that still holds its title and grade.
pub(crate) const MIN_CARD: usize = 20;
/// Narrowest card when three stand side by side.
pub(crate) const MIN_COLUMN: usize = 24;

#[derive(Clone, Copy)]
pub(crate) enum Direction {
    Download,
    Upload,
}

impl Direction {
    #[must_use]
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Download => "↓ Download",
            Self::Upload => "↑ Upload",
        }
    }
}

/// Colors of the report. Every colored item also has a word or an arrow that says the same.
#[derive(Clone, Copy)]
pub(crate) struct Paint {
    pub(crate) plain: bool,
    pub(crate) theme: Theme,
}

impl Paint {
    #[must_use]
    pub(crate) fn direction(self, text: &str, direction: Direction) -> String {
        if self.plain {
            return text.to_string();
        }
        // Blue for download, orange for upload.
        let (blue, orange) = match self.theme {
            Theme::Light => (26, 166),
            _ => (75, 214),
        };
        let code: u8 = match direction {
            Direction::Download => blue,
            Direction::Upload => orange,
        };
        let colored = text.color(XtermColors::from(code));
        if self.theme == Theme::HighContrast {
            colored.bold().to_string()
        } else {
            colored.to_string()
        }
    }

    #[must_use]
    pub(crate) fn dimmed(self, text: &str) -> String {
        if self.plain {
            text.to_string()
        } else {
            Colors::dimmed(text, self.theme)
        }
    }

    #[must_use]
    pub(crate) fn bold(self, text: &str) -> String {
        if self.plain {
            text.to_string()
        } else {
            Colors::bold(text, self.theme)
        }
    }

    #[must_use]
    pub(crate) fn grade(self, grade: LetterGrade) -> String {
        if self.plain {
            grade.as_str().to_string()
        } else {
            grade.color_str(false, self.theme)
        }
    }
}

pub(crate) struct Card {
    pub(crate) title: &'static str,
    pub(crate) direction: Option<Direction>,
    pub(crate) grade: Option<LetterGrade>,
    /// The value or state first, then its secondary lines.
    pub(crate) body: Vec<String>,
}

#[must_use]
pub(crate) fn valid(value: Option<f64>) -> Option<f64> {
    value.filter(|value| value.is_finite() && *value >= 0.0)
}

#[must_use]
pub(crate) fn clean(text: &str, width: usize) -> String {
    terminal::sanitize_display_text(text, width)
}

#[must_use]
pub(crate) fn wrap(text: &str, width: usize) -> Vec<String> {
    textwrap::wrap(text, width.max(1))
        .into_iter()
        .map(|line| line.into_owned())
        .collect()
}

#[must_use]
pub(crate) fn pad(text: &str, width: usize) -> String {
    format!(
        "{text}{}",
        " ".repeat(width.saturating_sub(console::measure_text_width(text)))
    )
}

/// One bordered card, `width` columns wide, with at least `height` body lines.
#[must_use]
pub(crate) fn boxed(card: &Card, width: usize, height: usize, paint: Paint) -> Vec<String> {
    let content = width.saturating_sub(4);
    let title = match card.direction {
        Some(direction) => paint.direction(card.title, direction),
        None => paint.bold(card.title),
    };
    let grade_width = card.grade.map_or(0, |grade| grade.as_str().len() + 3);
    let fill = width.saturating_sub(console::measure_text_width(card.title) + 5 + grade_width);
    let grade = card.grade.map_or_else(String::new, |grade| {
        format!(" {} {}", paint.grade(grade), paint.dimmed("─"))
    });
    let mut lines = vec![format!(
        "{} {title} {}{grade}{}",
        paint.dimmed("╭─"),
        paint.dimmed(&"─".repeat(fill)),
        paint.dimmed("╮"),
    )];
    let mut body = body_lines(card, content);
    body.resize(body.len().max(height), (false, String::new()));
    let side = paint.dimmed("│");
    for (first, text) in body {
        let padded = pad(&text, content);
        let padded = match card.direction {
            Some(direction) if first => paint.direction(&padded, direction),
            _ if first => paint.bold(&padded),
            _ => padded,
        };
        lines.push(format!("{side} {padded} {side}"));
    }
    lines.push(paint.dimmed(&format!("╰{}╯", "─".repeat(width.saturating_sub(2)))));
    lines
}

/// The wrapped body of a card. The flag marks the value or state.
#[must_use]
pub(crate) fn body_lines(card: &Card, width: usize) -> Vec<(bool, String)> {
    card.body
        .iter()
        .enumerate()
        .flat_map(|(index, text)| {
            wrap(text, width)
                .into_iter()
                .map(move |line| (index == 0, line))
        })
        .collect()
}

#[must_use]
pub(crate) fn card_lines(
    cards: &[Card; 3],
    width: usize,
    short: bool,
    paint: Paint,
) -> Vec<String> {
    let column = width.saturating_sub(2) / 3;
    if !short && column >= MIN_COLUMN {
        let height = cards
            .iter()
            .map(|card| body_lines(card, column - 4).len())
            .max()
            .unwrap_or(0);
        let [latency, download, upload] = cards
            .each_ref()
            .map(|card| boxed(card, column, height, paint));
        return latency
            .into_iter()
            .zip(download)
            .zip(upload)
            .map(|((latency, download), upload)| format!("{latency} {download} {upload}"))
            .collect();
    }
    if !short && width >= MIN_CARD {
        return cards
            .iter()
            .flat_map(|card| boxed(card, width, 0, paint))
            .collect();
    }
    cards
        .iter()
        .flat_map(|card| {
            let grade = card
                .grade
                .map_or_else(String::new, |grade| format!("  {}", grade.as_str()));
            wrap(
                &format!("{}: {}{grade}", card.title, card.body.join(", ")),
                width,
            )
        })
        .collect()
}
