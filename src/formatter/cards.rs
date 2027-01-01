// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Card report: latency, download and upload cards, then the overall grade and the details.
//!
//! This is the `dashboard` format and what plain `netspeed-cli` prints.

use owo_colors::{OwoColorize, XtermColors};

use super::dashboard::{self, Summary};
use crate::common;
use crate::error::Error;
use crate::grades::{self, LetterGrade};
use crate::history::{Change, Comparison};
use crate::profiles::UserProfile;
use crate::task_runner::Confidence;
use crate::terminal;
use crate::theme::{Colors, Theme};
use crate::transport::TerminationReason;
use crate::types::{PhaseResult, PhaseState, TestResult};

/// Widest report, so that it stays readable on large terminals.
const MAX_WIDTH: usize = 100;
/// Narrowest card that still holds its title and grade.
const MIN_CARD: usize = 20;
/// Narrowest card when three stand side by side.
const MIN_COLUMN: usize = 24;
/// Width of the label column in the details.
const LABEL_WIDTH: usize = 24;
/// Terminals shorter than this get plain lines without borders or blank lines.
const SHORT_HEIGHT: usize = 12;

#[derive(Clone, Copy)]
enum Direction {
    Download,
    Upload,
}

impl Direction {
    #[must_use]
    fn label(self) -> &'static str {
        match self {
            Self::Download => "↓ Download",
            Self::Upload => "↑ Upload",
        }
    }
}

/// Colors of the report. Every colored item also has a word or an arrow that says the same.
#[derive(Clone, Copy)]
struct Paint {
    plain: bool,
    theme: Theme,
}

impl Paint {
    #[must_use]
    fn direction(self, text: &str, direction: Direction) -> String {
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
    fn dimmed(self, text: &str) -> String {
        if self.plain {
            text.to_string()
        } else {
            Colors::dimmed(text, self.theme)
        }
    }

    #[must_use]
    fn bold(self, text: &str) -> String {
        if self.plain {
            text.to_string()
        } else {
            Colors::bold(text, self.theme)
        }
    }

    #[must_use]
    fn grade(self, grade: LetterGrade) -> String {
        if self.plain {
            grade.as_str().to_string()
        } else {
            grade.color_str(false, self.theme)
        }
    }
}

struct Card {
    title: &'static str,
    direction: Option<Direction>,
    grade: Option<LetterGrade>,
    /// The value or state first, then its secondary lines.
    body: Vec<String>,
}

#[must_use]
fn valid(value: Option<f64>) -> Option<f64> {
    value.filter(|value| value.is_finite() && *value >= 0.0)
}

#[must_use]
fn clean(text: &str, width: usize) -> String {
    terminal::sanitize_display_text(text, width)
}

#[must_use]
fn wrap(text: &str, width: usize) -> Vec<String> {
    textwrap::wrap(text, width.max(1))
        .into_iter()
        .map(|line| line.into_owned())
        .collect()
}

#[must_use]
fn pad(text: &str, width: usize) -> String {
    format!(
        "{text}{}",
        " ".repeat(width.saturating_sub(console::measure_text_width(text)))
    )
}

#[must_use]
fn latency_card(result: &TestResult, profile: UserProfile) -> Card {
    let ping = valid(result.ping);
    let mut body = match ping {
        Some(ping) => vec![format!("{ping:.1} ms")],
        None => absent(&result.phases.ping, false),
    };
    if let Some(jitter) = valid(result.jitter) {
        body.push(format!("jitter {jitter:.1} ms"));
    }
    if let Some(loss) = valid(result.packet_loss).filter(|loss| *loss <= 100.0) {
        body.push(format!("loss {loss:.1}%"));
    }
    Card {
        title: "Latency",
        direction: None,
        grade: ping.map(|ping| grades::grade_ping(ping, profile)),
        body,
    }
}

/// The lines of a card that has no value: skipped, failed or unavailable.
#[must_use]
fn absent(phase: &PhaseResult, skipped: bool) -> Vec<String> {
    let reason = phase.reason.as_deref().map(|reason| clean(reason, 80));
    if skipped || phase.state == PhaseState::Skipped {
        let mut lines = vec!["skipped".to_string()];
        lines.extend(reason);
        lines
    } else if let Some(reason) = reason {
        vec!["failed".to_string(), reason]
    } else {
        vec!["unavailable".to_string(), "no measurement".to_string()]
    }
}

#[must_use]
fn transfer_card(direction: Direction, result: &TestResult, summary: &Summary) -> Card {
    let (phase, skipped, value, headline, peak) = match direction {
        Direction::Download => (
            &result.phases.download,
            summary.skipped.download,
            result.download,
            summary.dl_mbps,
            summary.dl_peak_mbps,
        ),
        Direction::Upload => (
            &result.phases.upload,
            summary.skipped.upload,
            result.upload,
            summary.ul_mbps,
            summary.ul_peak_mbps,
        ),
    };
    let measured = valid(value).filter(|_| valid(Some(headline)).is_some());
    let mut card = Card {
        title: direction.label(),
        direction: Some(direction),
        grade: None,
        body: Vec::new(),
    };
    let Some(bps) = measured.filter(|_| !skipped) else {
        card.body = absent(phase, skipped);
        return card;
    };
    // Graded from the average, like `download_grade` and `upload_grade` in JSON.
    let grade = match direction {
        Direction::Download => grades::grade_download,
        Direction::Upload => grades::grade_upload,
    };
    card.grade = Some(grade(bps / 1_000_000.0, summary.profile));
    card.body
        .push(dashboard::format_rate(headline, summary.bytes));
    if let Some(peak) = valid(Some(peak)) {
        card.body.push(format!(
            "peak {}",
            dashboard::format_rate(peak, summary.bytes)
        ));
    }
    if phase.reason.is_some() {
        card.body.push("degraded".to_string());
    }
    card
}

/// One bordered card, `width` columns wide, with at least `height` body lines.
#[must_use]
fn boxed(card: &Card, width: usize, height: usize, paint: Paint) -> Vec<String> {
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
fn body_lines(card: &Card, width: usize) -> Vec<(bool, String)> {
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
fn card_lines(cards: &[Card; 3], width: usize, short: bool, paint: Paint) -> Vec<String> {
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

#[must_use]
fn header_lines(result: &TestResult, width: usize, paint: Paint) -> Vec<String> {
    let name = if result.probe.is_some() {
        "▂▄▆█ netspeed · path rating"
    } else {
        "▂▄▆█ netspeed"
    };
    let server = if result.probe.is_some() {
        format!(
            "{}, path to this Probe only",
            clean(&result.server.name, width)
        )
    } else if result.server.id == "explicit" {
        // `--server-url` has no name or location to show.
        clean(&result.server.sponsor, width)
    } else {
        let distance = clean(&common::format_distance(result.server.distance), 12);
        let room = width.saturating_sub(distance.len() + 3);
        let place = clean(
            &format!("{}, {}", result.server.sponsor, result.server.name),
            room,
        );
        format!("{place} ({distance})")
    };
    let used = console::measure_text_width(name) + console::measure_text_width(&server);
    if used + 2 <= width {
        let gap = " ".repeat(width - used);
        vec![format!(
            "{}{gap}{}",
            paint.bold(name),
            paint.dimmed(&server)
        )]
    } else {
        let mut lines = vec![paint.bold(name)];
        lines.extend(wrap(&server, width));
        lines
    }
}

/// Measurement caveats, which no narrower layout may drop.
#[must_use]
fn caveats(result: &TestResult, summary: &Summary, width: usize) -> Vec<String> {
    let mut notes = Vec::new();
    for (label, phase, skipped) in [
        (
            "Download",
            &result.phases.download,
            summary.skipped.download,
        ),
        ("Upload", &result.phases.upload, summary.skipped.upload),
    ] {
        if let Some(reason) = phase.reason.as_deref().filter(|_| !skipped) {
            notes.push(format!("{label} degraded: {}", clean(reason, 120)));
        }
    }
    for (label, confidence, termination, skipped) in [
        (
            "Download",
            &result.download_confidence,
            &result.download_termination_reason,
            summary.skipped.download,
        ),
        (
            "Upload",
            &result.upload_confidence,
            &result.upload_termination_reason,
            summary.skipped.upload,
        ),
    ] {
        if !skipped
            && *confidence == Some(Confidence::Low)
            && *termination == Some(TerminationReason::MaxBytes)
        {
            notes.push(format!(
                "Warning: {label} byte cap limited the measurement; confidence is low."
            ));
        }
    }
    if !summary.skipped.upload {
        notes.extend(dashboard::bursty_upload_note(
            result,
            summary.ul_mbps,
            summary.bytes,
        ));
    }
    notes.iter().flat_map(|note| wrap(note, width)).collect()
}

#[must_use]
fn grade_lines(
    result: &TestResult,
    profile: UserProfile,
    width: usize,
    paint: Paint,
) -> Vec<String> {
    let measured = [result.ping, result.jitter, result.download, result.upload]
        .iter()
        .any(Option::is_some);
    if !measured {
        return wrap("Assessment unavailable: nothing was measured", width);
    }
    let grade = grades::grade_overall(
        result.ping,
        result.jitter,
        result.download,
        result.upload,
        profile,
    );
    let user = match profile {
        UserProfile::PowerUser => "power user",
        UserProfile::Gamer => "gamer",
        UserProfile::Streamer => "streamer",
        UserProfile::RemoteWorker => "remote worker",
        UserProfile::Casual => "casual user",
    };
    let rating = if result.probe.is_some() {
        "path rating for a"
    } else {
        "for a"
    };
    let text = format!(
        "{}  {}  {rating} {user}",
        grade.as_str(),
        grade.description()
    );
    let mut lines = wrap(&text, width);
    if let Some(rest) = lines
        .first()
        .and_then(|first| first.strip_prefix(grade.as_str()))
        .map(str::to_string)
    {
        lines[0] = format!("{}{rest}", paint.grade(grade));
    }
    lines
}

/// A labelled detail, on one line when it fits.
#[must_use]
fn row(label: &str, value: &str, width: usize) -> Vec<String> {
    if LABEL_WIDTH + console::measure_text_width(value) <= width {
        return vec![format!("{}{value}", pad(label, LABEL_WIDTH))];
    }
    let mut lines = wrap(label, width);
    lines.extend(
        wrap(value, width.saturating_sub(2))
            .into_iter()
            .map(|line| format!("  {line}")),
    );
    lines
}

/// Samples as bars from zero, averaged down to at most `width` columns.
#[must_use]
fn throughput_chart(samples: &[f64], width: usize) -> Option<String> {
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let samples: Vec<f64> = samples
        .iter()
        .copied()
        .filter_map(|sample| valid(Some(sample)))
        .collect();
    let columns = width.min(samples.len());
    if columns < 2 {
        return None;
    }
    let max = samples.iter().copied().fold(0.0_f64, f64::max);
    Some(
        (0..columns)
            .map(|column| {
                let start = column * samples.len() / columns;
                let end = (column + 1) * samples.len() / columns;
                let mean = samples[start..end].iter().sum::<f64>() / (end - start) as f64;
                let level = if max > 0.0 {
                    (mean / max * (BARS.len() - 1) as f64).round() as usize
                } else {
                    0
                };
                BARS[level.min(BARS.len() - 1)]
            })
            .collect(),
    )
}

#[must_use]
fn load_latency(result: &TestResult, direction: Direction, summary: &Summary) -> String {
    let (arrow, load, phase, skipped) = match direction {
        Direction::Download => (
            "↓",
            result.latency_download,
            &result.phases.download,
            summary.skipped.download,
        ),
        Direction::Upload => (
            "↑",
            result.latency_upload,
            &result.phases.upload,
            summary.skipped.upload,
        ),
    };
    if skipped || phase.state == PhaseState::Skipped {
        return format!("{arrow} skipped");
    }
    let Some(load) = valid(load) else {
        return format!("{arrow} unavailable");
    };
    match valid(result.ping) {
        Some(idle) => format!("{arrow} {load:.1} ms (+{:.1})", (load - idle).max(0.0)),
        None => format!("{arrow} {load:.1} ms"),
    }
}

/// Which figure the download and upload cards show.
#[must_use]
fn speed_basis(result: &TestResult) -> Option<String> {
    let shown: Vec<(&str, bool)> = [
        ("↓", result.download, result.download_sustained_bps),
        ("↑", result.upload, result.upload_sustained_bps),
    ]
    .into_iter()
    .filter(|(_, value, _)| value.is_some())
    .map(|(arrow, _, sustained)| (arrow, dashboard::has_usable_sustained(sustained)))
    .collect();
    if !shown.iter().any(|(_, sustained)| *sustained) {
        return None;
    }
    const SUSTAINED: &str = "sustained (median of the P30-P90 band)";
    if shown.iter().all(|(_, sustained)| *sustained) {
        return Some(SUSTAINED.to_string());
    }
    Some(
        shown
            .iter()
            .map(|(arrow, sustained)| {
                format!("{arrow} {}", if *sustained { SUSTAINED } else { "average" })
            })
            .collect::<Vec<_>>()
            .join(", "),
    )
}

#[must_use]
fn comparison_text(comparison: &Comparison) -> String {
    let changes = [
        ("↓", comparison.download.as_ref()),
        ("↑", comparison.upload.as_ref()),
    ];
    let word = |change: &Change| {
        let percent = change.percent;
        if percent.abs() < 3.0 {
            "on par".to_string()
        } else if percent > 0.0 {
            format!("{percent:.0}% faster")
        } else {
            format!("{:.0}% slower", percent.abs())
        }
    };
    let present: Vec<_> = changes
        .into_iter()
        .filter_map(|(arrow, change)| change.map(|change| (arrow, change)))
        .collect();
    let mut text = present
        .iter()
        .map(|(arrow, change)| format!("{arrow} {}", word(change)))
        .collect::<Vec<_>>()
        .join("   ");
    let mut runs: Vec<usize> = present.iter().map(|(_, change)| change.runs).collect();
    runs.dedup();
    let runs = runs
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(" and ");
    text.push_str(&format!("   (average of last {runs} runs)"));
    text
}

#[must_use]
fn detail_lines(
    result: &TestResult,
    summary: &Summary,
    comparison: Option<&Comparison>,
    width: usize,
    paint: Paint,
) -> Vec<String> {
    let mut lines = row(
        "Latency under load",
        &format!(
            "{}   {}",
            load_latency(result, Direction::Download, summary),
            load_latency(result, Direction::Upload, summary)
        ),
        width,
    );
    let chart_width = if width >= LABEL_WIDTH + 16 {
        (width - LABEL_WIDTH).min(48)
    } else {
        width.saturating_sub(2)
    };
    for (label, direction, samples) in [
        (
            "Download over time",
            Direction::Download,
            &result.download_samples,
        ),
        (
            "Upload over time",
            Direction::Upload,
            &result.upload_samples,
        ),
    ] {
        if let Some(chart) = samples
            .as_deref()
            .and_then(|samples| throughput_chart(samples, chart_width))
        {
            lines.extend(row(label, &paint.direction(&chart, direction), width));
        }
    }
    let used: Vec<String> = [
        (summary.dl_bytes, summary.skipped.download, "down"),
        (summary.ul_bytes, summary.skipped.upload, "up"),
    ]
    .into_iter()
    .filter(|(_, skipped, _)| !skipped)
    .map(|(bytes, _, way)| format!("{} {way}", common::format_data_size(bytes)))
    .collect();
    if !used.is_empty() {
        lines.extend(row("Data used", &used.join(", "), width));
    }
    if let Some(basis) = speed_basis(result) {
        lines.extend(row("Speeds shown", &basis, width));
    }
    if let Some(comparison) = comparison {
        lines.extend(row(
            "Compared with usual",
            &comparison_text(comparison),
            width,
        ));
    }
    lines
}

/// Print the card report to stderr.
///
/// # Errors
///
/// Returns [`Error::IoError`] if stderr cannot be written.
pub(crate) fn show(
    result: &TestResult,
    summary: &Summary,
    comparison: Option<&Comparison>,
) -> Result<(), Error> {
    use std::io::Write;
    let (width, height) = terminal_size::terminal_size_of(std::io::stderr())
        .map(|(width, height)| (width.0 as usize, height.0 as usize))
        .unwrap_or((90, 24));
    std::io::stderr()
        .lock()
        .write_all(render(result, summary, comparison, width, height).as_bytes())?;
    Ok(())
}

/// Lay out the report for a terminal of `term_w` columns and `term_h` rows.
#[must_use]
fn render(
    result: &TestResult,
    summary: &Summary,
    comparison: Option<&Comparison>,
    term_w: usize,
    term_h: usize,
) -> String {
    let mut presented = result.clone();
    for value in [
        &mut presented.ping,
        &mut presented.jitter,
        &mut presented.download,
        &mut presented.upload,
    ] {
        *value = valid(*value);
    }
    let skipped_phase = |phase: &PhaseResult| phase.state == PhaseState::Skipped;
    if summary.skipped.download || skipped_phase(&result.phases.download) {
        presented.download = None;
        presented.download_samples = None;
        presented.latency_download = None;
        presented.download_cv = None;
    }
    if summary.skipped.upload || skipped_phase(&result.phases.upload) {
        presented.upload = None;
        presented.upload_samples = None;
        presented.latency_upload = None;
        presented.upload_cv = None;
    }
    let result = &presented;
    let paint = Paint {
        plain: terminal::no_color() || summary.theme == Theme::Monochrome,
        theme: summary.theme,
    };
    // The last column stays free, so that no terminal wraps a full line.
    let usable = term_w.saturating_sub(1).min(MAX_WIDTH);
    let indent = if usable >= MIN_CARD + 2 { 2 } else { 0 };
    let width = usable - indent;
    let short = term_h < SHORT_HEIGHT;

    let mut grade = grade_lines(result, summary.profile, width, paint);
    if let Some(text) = super::verdict::verdict(result, summary.profile) {
        grade.extend(wrap(&text, width));
    }
    let rule = vec![paint.dimmed(&"─".repeat(width))];
    let cards = [
        latency_card(result, summary.profile),
        transfer_card(Direction::Download, result, summary),
        transfer_card(Direction::Upload, result, summary),
    ];
    let mut body = card_lines(&cards, width, short, paint);
    body.extend(caveats(result, summary, width));
    let mut details = rule.clone();
    details.extend(detail_lines(result, summary, comparison, width, paint));
    details.extend(rule);

    let mut output = String::from("\n");
    for block in [header_lines(result, width, paint), body, grade, details] {
        for line in block {
            output.push_str(&" ".repeat(indent));
            output.push_str(&console::truncate_str(&line, width, ""));
            output.push('\n');
        }
        if !short {
            output.push('\n');
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formatter::SkipState;
    use crate::types::ProbeTarget;

    fn summary() -> Summary {
        Summary {
            dl_mbps: 612.4,
            dl_peak_mbps: 648.0,
            dl_bytes: 776_000_000,
            dl_duration: 10.0,
            ul_mbps: 268.1,
            ul_peak_mbps: 281.7,
            ul_bytes: 334_000_000,
            ul_duration: 10.0,
            elapsed: std::time::Duration::from_secs(25),
            profile: UserProfile::PowerUser,
            theme: Theme::Monochrome,
            bytes: false,
            skipped: SkipState::default(),
        }
    }

    fn result() -> TestResult {
        let mut result = TestResult {
            ping: Some(9.2),
            jitter: Some(1.4),
            download: Some(612_400_000.0),
            upload: Some(268_100_000.0),
            latency_download: Some(14.6),
            latency_upload: Some(41.0),
            download_samples: Some((1..=47).map(f64::from).collect()),
            upload_samples: Some(vec![5.0; 47]),
            ..TestResult::default()
        };
        result.server.id = "1".into();
        result.server.sponsor = "Example Fiber".into();
        result.server.name = "Springfield".into();
        result.server.distance = 12.0;
        result
    }

    fn report(result: &TestResult, summary: &Summary, width: usize) -> String {
        render(result, summary, None, width, 40)
    }

    #[test]
    fn wide_report_shows_three_cards_the_grade_and_the_details() {
        let report = report(&result(), &summary(), 100);
        let titles = report
            .lines()
            .find(|line| line.contains("─ Latency"))
            .unwrap();
        assert!(titles.contains("─ ↓ Download"), "{report}");
        assert!(titles.contains("─ ↑ Upload"), "{report}");
        for text in [
            "▂▄▆█ netspeed",
            "Example Fiber, Springfield (12.0 km)",
            "9.2 ms",
            "jitter 1.4 ms",
            "612.4 Mb/s",
            "peak 648.0 Mb/s",
            "268.1 Mb/s",
            "for a power user",
            "Fast and steady. Latency rises during uploads, so calls and games may lag while",
            "↓ 14.6 ms (+5.4)   ↑ 41.0 ms (+31.8)",
            "Download over time",
            "Upload over time",
            "740.1 MB down, 318.5 MB up",
        ] {
            assert!(report.contains(text), "{text}: {report}");
        }
        assert!(!report.contains("Compared with usual"), "{report}");
        assert!(!report.contains("path"), "{report}");
        assert!(!report.contains('\u{1b}'), "{report}");
    }

    #[test]
    fn latency_under_load_is_shown_for_every_profile() {
        for profile in [
            UserProfile::PowerUser,
            UserProfile::Gamer,
            UserProfile::Streamer,
            UserProfile::RemoteWorker,
            UserProfile::Casual,
        ] {
            let summary = Summary {
                profile,
                ..summary()
            };
            let report = report(&result(), &summary, 100);
            assert!(report.contains("Latency under load"), "{report}");
        }
    }

    #[test]
    fn skipped_failed_unavailable_and_zero_are_different_in_text() {
        let download_card = |result: &TestResult, summary: &Summary| {
            let report = report(result, summary, 40);
            let start = report.find("↓ Download").unwrap();
            let end = report.find("↑ Upload").unwrap();
            report[start..end].to_string()
        };
        let mut result = result();

        result.download = Some(0.0);
        let zero = download_card(
            &result,
            &Summary {
                dl_mbps: 0.0,
                ..summary()
            },
        );
        assert!(zero.contains("0.00 Mb/s"), "{zero}");

        result.download = None;
        let unavailable = download_card(&result, &summary());
        assert!(unavailable.contains("unavailable"), "{unavailable}");

        result.phases.download.reason = Some("4 of 4 streams failed".into());
        let failed = download_card(&result, &summary());
        assert!(
            failed.contains("failed") && failed.contains("4 of 4"),
            "{failed}"
        );

        result.phases.download = PhaseResult::skipped("disabled by user");
        let skipped = download_card(&result, &summary());
        assert!(
            skipped.contains("skipped") && skipped.contains("disabled by user"),
            "{skipped}"
        );
        assert!(!skipped.contains("Mb/s"), "{skipped}");
    }

    #[test]
    fn skipped_upload_has_no_upload_figures_in_the_details() {
        let mut summary = summary();
        summary.skipped.upload = true;
        let report = report(&result(), &summary, 100);
        assert!(report.contains("↑ skipped"), "{report}");
        assert!(!report.contains("Upload over time"), "{report}");
        assert!(!report.contains("MB up"), "{report}");
    }

    #[test]
    fn degraded_and_capped_transfers_keep_their_caveats() {
        let mut result = result();
        result.phases.download.reason = Some("2 of 4 streams failed".into());
        result.upload_confidence = Some(Confidence::Low);
        result.upload_termination_reason = Some(TerminationReason::MaxBytes);
        for (width, height) in [(100, 40), (30, 8)] {
            let report = render(&result, &summary(), None, width, height);
            let words = report.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(
                words.contains("Download degraded: 2 of 4 streams failed"),
                "{report}"
            );
            assert!(
                words.contains("Warning: Upload byte cap limited"),
                "{report}"
            );
        }
    }

    #[test]
    fn probe_run_is_labelled_as_a_path_rating() {
        let mut result = result();
        result.server.name = "http://127.0.0.1:8787".into();
        result.probe = Some(ProbeTarget {
            url: result.server.name.clone(),
            version: "0.18.0".into(),
            api_version: 1,
        });
        let report = report(&result, &summary(), 100);
        assert!(report.contains("netspeed · path rating"), "{report}");
        assert!(report.contains("path rating for a power user"), "{report}");
        assert!(report.contains("path to this Probe only"), "{report}");
        assert!(!report.contains(" km"), "{report}");
    }

    #[test]
    fn comparison_names_each_direction_in_words() {
        let comparison = Comparison {
            download: Some(Change {
                percent: 21.2,
                runs: 7,
            }),
            upload: Some(Change {
                percent: -11.0,
                runs: 7,
            }),
        };
        let report = render(&result(), &summary(), Some(&comparison), 100, 40);
        assert!(
            report.contains("↓ 21% faster   ↑ 11% slower   (average of last 7 runs)"),
            "{report}"
        );
        let comparison = Comparison {
            download: Some(Change {
                percent: 1.0,
                runs: 7,
            }),
            upload: None,
        };
        let report = render(&result(), &summary(), Some(&comparison), 100, 40);
        assert!(report.contains("↓ on par   (average"), "{report}");
    }

    #[test]
    fn report_fits_narrow_and_short_terminals_with_long_and_wide_names() {
        let mut result = result();
        result.server.sponsor = "東京光通信ネットワーク株式会社 ".repeat(6);
        result.server.name = "A Very Long Server Name ".repeat(6);
        result.phases.upload.reason = Some("2 of 4 streams failed".into());
        let comparison = Comparison {
            download: Some(Change {
                percent: 21.0,
                runs: 20,
            }),
            upload: Some(Change {
                percent: 11.0,
                runs: 19,
            }),
        };
        for theme in [
            Theme::Dark,
            Theme::Light,
            Theme::HighContrast,
            Theme::Monochrome,
        ] {
            let summary = Summary { theme, ..summary() };
            for width in [1, 12, 22, 23, 40, 60, 76, 77, 80, 120, 240] {
                for height in [4, 11, 12, 24, 50] {
                    let report = render(&result, &summary, Some(&comparison), width, height);
                    for line in report.lines() {
                        assert!(
                            console::measure_text_width(line) < width,
                            "{width}x{height}: {line:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn cards_keep_their_borders_aligned() {
        for width in [23, 40, 77, 80, 100] {
            let report = report(&result(), &summary(), width);
            let widths: std::collections::HashSet<_> = report
                .lines()
                .filter(|line| line.trim_start().starts_with(['╭', '│', '╰']))
                .map(console::measure_text_width)
                .collect();
            assert_eq!(widths.len(), 1, "{width}: {report}");
        }
    }

    #[test]
    fn short_terminal_drops_borders_and_blank_lines() {
        let report = render(&result(), &summary(), None, 80, 8);
        assert!(!report.contains('╭'), "{report}");
        assert_eq!(report.matches("\n\n").count(), 0, "{report}");
        assert!(report.contains("↓ Download: 612.4 Mb/s"), "{report}");
    }

    #[test]
    fn chart_keeps_the_end_of_a_long_run() {
        let mut samples = vec![100.0; 90];
        samples.extend([0.0; 10]);
        let chart = throughput_chart(&samples, 20).unwrap();
        assert_eq!(chart.chars().count(), 20);
        assert!(chart.ends_with("▁▁"), "{chart}");
    }
}
