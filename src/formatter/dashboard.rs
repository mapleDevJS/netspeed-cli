// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! The `detailed` report: gauges and sparklines, or linear text with `--minimal`.

use crate::common;
use crate::error::Error;
use crate::formatter::SkipState;
use crate::grades::{self, LetterGrade};
use crate::profiles::UserProfile;
use crate::terminal;
use crate::theme::{Colors, Theme};
use crate::types::TestResult;
use owo_colors::OwoColorize;

#[derive(Clone)]
pub struct Summary {
    pub dl_mbps: f64,
    pub dl_peak_mbps: f64,
    pub dl_bytes: u64,
    pub dl_duration: f64,
    pub ul_mbps: f64,
    pub ul_peak_mbps: f64,
    pub ul_bytes: u64,
    pub ul_duration: f64,
    pub elapsed: std::time::Duration,
    pub profile: UserProfile,
    pub theme: Theme,
    pub bytes: bool,
    pub skipped: SkipState,
}

/// Round up to the nearest visually clean scale breakpoint (Mb/s).
fn gauge_scale(peak_mbps: f64) -> f64 {
    const BREAKPOINTS: &[f64] = &[50.0, 100.0, 250.0, 500.0, 1000.0, 2500.0, 5000.0, 10000.0];
    BREAKPOINTS
        .iter()
        .copied()
        .find(|&b| b >= peak_mbps * 1.1)
        .unwrap_or(peak_mbps * 1.1)
}

fn render_sparkline_from_samples(samples: &[f64], width: usize) -> String {
    let samples: Vec<f64> = samples
        .iter()
        .copied()
        .filter(|sample| sample.is_finite() && *sample >= 0.0)
        .collect();
    if samples.len() < 2 || width < 2 {
        return String::new();
    }
    let chars = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let len = width.min(samples.len());
    let min = samples.iter().cloned().reduce(f64::min).unwrap_or(0.0);
    let max = samples.iter().cloned().reduce(f64::max).unwrap_or(1.0);
    let range = max - min;
    if range < 0.001 {
        return chars[4].to_string().repeat(len);
    }
    let step = if samples.len() > len {
        samples.len() / len
    } else {
        1
    };
    (0..len)
        .map(|i| {
            let idx = ((i * step) + (step / 2)).min(samples.len() - 1);
            let norm = ((samples[idx] - min) / range).clamp(0.0, 1.0);
            let ci = (norm * (chars.len() - 1) as f64).round() as usize;
            chars[ci.clamp(0, chars.len() - 1)]
        })
        .collect()
}

fn speed_trend(samples: &[f64]) -> &'static str {
    let samples: Vec<f64> = samples
        .iter()
        .copied()
        .filter(|sample| sample.is_finite() && *sample >= 0.0)
        .collect();
    if samples.len() < 6 {
        return "→";
    }
    let n = samples.len();
    let recent: f64 = samples[n - 2..].iter().copied().sum::<f64>() / 2.0;
    let older: f64 = samples[n - 5..n - 2].iter().copied().sum::<f64>() / 3.0;
    let ratio = recent / older.max(0.01);
    if ratio > 1.05 {
        "↑"
    } else if ratio < 0.95 {
        "↓"
    } else {
        "→"
    }
}

/// Renders the boxed header panel with grade, score, and quality description.
pub fn boxed_header(grade: &LetterGrade, nc: bool, theme: Theme, term_w: usize) -> String {
    boxed_header_titled(grade, "NETSPEED", nc, theme, term_w)
}

/// Header title for a result: Probe runs describe only the path to the Probe,
/// so they are labelled "PATH RATING" rather than as an internet-speed verdict.
pub(crate) fn header_title(result: &TestResult) -> &'static str {
    if result.probe.is_some() {
        "PATH RATING"
    } else {
        "NETSPEED"
    }
}

pub fn boxed_header_titled(
    grade: &LetterGrade,
    title: &str,
    nc: bool,
    theme: Theme,
    term_w: usize,
) -> String {
    let box_w = term_w.min(80);
    if box_w < 24 {
        return console::truncate_str(
            &format!("{title} {} · {}", grade.as_str(), grade.score() as u32),
            box_w,
            "",
        )
        .into_owned();
    }
    // inner_w: space between │ chars (box_w - 2 leading spaces - 2 border chars)
    let inner_w = box_w.saturating_sub(4);
    // content_w: usable space inside padding (inner_w - 2 leading spaces - 2 trailing spaces)
    let content_w = inner_w.saturating_sub(4);

    let score = grade.score() as u32;
    let grade_str = grade.as_str();
    let right_text = format!("{grade_str} · {score}");
    let right_vis = console::measure_text_width(&right_text);
    // Reserve the actual grade width and a gap before truncating the label.
    // A+ and a three-digit score need more room than A and a two-digit score.
    let label = format!("◉ {title}  ·  {}", grade.description());
    let left_text = console::truncate_str(&label, content_w.saturating_sub(right_vis + 2), "…");
    let left_vis = console::measure_text_width(&left_text);
    let padding = content_w.saturating_sub(left_vis + right_vis);

    let top = format!("  ┌{}┐", "─".repeat(inner_w));
    let bot = format!("  └{}┘", "─".repeat(inner_w));

    if nc {
        let mid = format!("  │  {left_text}{}{}  │", " ".repeat(padding), right_text);
        format!("{top}\n{mid}\n{bot}")
    } else {
        let left_col = Colors::bold(&left_text, theme);
        let right_col = format!(
            "{}{}",
            grade.color_str(nc, theme),
            Colors::dimmed(&format!(" · {score}"), theme),
        );
        let top_col = format!("  ┌{}┐", "─".repeat(inner_w).dimmed());
        let bot_col = format!("  └{}┘", "─".repeat(inner_w).dimmed());
        let mid = format!("  │  {left_col}{}{}  │", " ".repeat(padding), right_col);
        format!("{top_col}\n{mid}\n{bot_col}")
    }
}

/// Two-line speed block: gauge + hero value on line 1, sparkline + trend on line 2.
#[allow(
    clippy::too_many_arguments,
    reason = "keeps the pure rendering inputs explicit"
)]
fn speed_block(
    dir: &str,
    label: &str,
    speed_mbps: f64,
    peak_mbps: Option<f64>,
    max_mbps: f64,
    theme: Theme,
    gauge_w: usize,
    sparkline: &str,
    trend: &str,
    nc: bool,
    bytes: bool,
) -> String {
    let pct = (speed_mbps / max_mbps).clamp(0.0, 1.0);
    let filled = (pct * gauge_w as f64).round() as usize;
    let bar = format!(
        "{}{}",
        "█".repeat(filled),
        "░".repeat(gauge_w.saturating_sub(filled))
    );

    let speed_str = format_rate(speed_mbps, bytes);
    let peak_str = peak_mbps
        .filter(|value| value.is_finite() && *value >= 0.0)
        .map(|value| format!("peak {}", format_rate(value, bytes)));

    if gauge_w == 0 {
        let first = format!("  {dir}  {label}: {speed_str}");
        let mut lines = vec![first];
        if !sparkline.is_empty() {
            lines.push(format!("     {sparkline}  {trend}"));
        }
        if let Some(peak_str) = peak_str {
            lines.push(format!("     {peak_str}"));
        }
        return lines.join("\n");
    }

    // Prefix before the bar: "  {dir(1)}  {label(10)}  " = 17 visible chars.
    // Compute from plain text so the indent is the same in both nc and color paths.
    let indent = " ".repeat(2 + dir.chars().count() + 2 + 10 + 2);

    if nc {
        let peak = peak_str
            .as_deref()
            .map(|text| format!("   {text}"))
            .unwrap_or_default();
        let line1 = format!("  {dir}  {label:<10}  {bar}  {speed_str}{peak}");
        if sparkline.is_empty() {
            line1
        } else {
            format!("{line1}\n{indent}{sparkline}   {trend}")
        }
    } else {
        let bar_col = Colors::muted(&bar, theme);
        let speed_col = if dir == "↓" {
            Colors::info(&speed_str, theme)
        } else {
            Colors::header(&speed_str, theme)
        };
        let dir_col = Colors::muted(dir, theme);
        // Pad the plain label to 10 visible chars BEFORE colorizing so ANSI bytes
        // don't confuse Rust's format-string width specifier.
        let label_col = Colors::dimmed(&format!("{label:<10}"), theme);
        let peak_col = peak_str
            .as_deref()
            .map(|text| format!("   {}", Colors::dimmed(text, theme)))
            .unwrap_or_default();
        let trend_col = Colors::dimmed(trend, theme);

        let line1 = format!("  {dir_col}  {label_col}  {bar_col}  {speed_col}{peak_col}");

        if sparkline.is_empty() {
            line1
        } else {
            let spark_col = if dir == "↓" {
                Colors::info(sparkline, theme)
            } else {
                Colors::header(sparkline, theme)
            };
            format!("{line1}\n{indent}{spark_col}   {trend_col}")
        }
    }
}

pub(super) fn format_rate(mbps: f64, bytes: bool) -> String {
    let value = if bytes { mbps / 8.0 } else { mbps };
    let (value, unit) = if bytes {
        if value < 1.0 {
            (value * 1000.0, "KB/s")
        } else if value < 1000.0 {
            (value, "MB/s")
        } else {
            (value / 1000.0, "GB/s")
        }
    } else if value < 1000.0 {
        (value, "Mb/s")
    } else {
        (value / 1000.0, "Gb/s")
    };
    if value < 10.0 {
        format!("{value:.2} {unit}")
    } else {
        format!("{value:.1} {unit}")
    }
}

/// Combined single-line latency + jitter + packet loss row.
fn latency_row(
    ping_ms: f64,
    jitter: Option<f64>,
    packet_loss: Option<f64>,
    nc: bool,
    theme: Theme,
    term_w: usize,
) -> String {
    let mut metrics = vec![format!("Latency {ping_ms:.1} ms")];
    if let Some(jitter) = jitter.filter(|v| v.is_finite() && *v >= 0.0) {
        metrics.push(format!("Jitter {jitter:.1} ms"));
    }
    if let Some(loss) = packet_loss.filter(|v| v.is_finite() && *v >= 0.0) {
        metrics.push(format!("Packet loss {loss:.1}%"));
    }
    if term_w < 72 {
        return metrics
            .into_iter()
            .map(|metric| format!("  {metric}"))
            .collect::<Vec<_>>()
            .join("\n");
    }
    let content = metrics.join("   ·   ");
    if nc {
        format!("  ◈  {content}")
    } else {
        format!(
            "  {}  {}",
            Colors::muted("◈", theme),
            Colors::info(&content, theme)
        )
    }
}

/// Dashed thin separator line.
fn thin_separator(w: usize, nc: bool, theme: Theme) -> String {
    let line = "╌".repeat(w.saturating_sub(4).min(78));
    if nc {
        format!("  {line}")
    } else {
        format!("  {}", Colors::dimmed(&line, theme))
    }
}

/// Inline connection info lines (server + client).
fn sanitize_metadata(text: &str, max_width: usize) -> String {
    terminal::sanitize_display_text(text, max_width)
}

fn connection_info(result: &TestResult, nc: bool, theme: Theme, term_w: usize) -> String {
    let distance = sanitize_metadata(&common::format_distance(result.server.distance), 12);
    let field_width = (term_w.saturating_sub(50) / 2).clamp(8, 48);
    let sponsor = sanitize_metadata(&result.server.sponsor, field_width);
    // A Probe has no location: show its address and what the result covers.
    let (country, distance, place_label) = if result.probe.is_some() {
        (
            sanitize_metadata(&result.server.name, field_width.max(20)),
            "path to this Probe only".to_string(),
            "Target:",
        )
    } else {
        (
            sanitize_metadata(
                &format!("{}, {}", result.server.name, result.server.country),
                field_width.max(20),
            ),
            distance,
            "Location:",
        )
    };
    let server_line = if term_w < 100 && nc {
        format!("  Server: {sponsor}\n  {place_label} {country} · {distance}")
    } else if term_w < 100 {
        format!(
            "  {} {}\n  {} {} · {}",
            Colors::dimmed("Server:", theme),
            Colors::bold(&sponsor, theme),
            Colors::dimmed(place_label, theme),
            Colors::dimmed(&country, theme),
            Colors::dimmed(&distance, theme),
        )
    } else if nc {
        format!(
            "  ◈  Server    {}  ·  {}  ·  {}",
            sponsor, country, distance
        )
    } else {
        let lbl = Colors::muted("◈", theme);
        format!(
            "  {lbl}  {}    {}  {}  {}  {}  {}",
            Colors::dimmed("Server", theme),
            sponsor,
            Colors::muted("·", theme),
            Colors::dimmed(&country, theme),
            Colors::muted("·", theme),
            Colors::dimmed(&distance, theme),
        )
    };

    let client_line = result.client_ip.as_deref().map(|ip| {
        let ip = sanitize_metadata(ip, field_width);
        if nc {
            format!("\n  ◈  Client    {ip}")
        } else {
            let lbl = Colors::muted("◈", theme);
            format!(
                "\n  {lbl}  {}    {}",
                Colors::dimmed("Client", theme),
                Colors::dimmed(&ip, theme),
            )
        }
    });

    match client_line {
        Some(cl) => format!("{server_line}{cl}"),
        None => server_line,
    }
}

/// Single-line data transfer summary.
fn data_summary(summary: &Summary, nc: bool, theme: Theme, term_w: usize) -> String {
    let elapsed = summary.elapsed.as_secs_f64();
    let total = summary.dl_bytes.saturating_add(summary.ul_bytes);

    let mut parts: Vec<String> = Vec::new();

    if summary.dl_bytes > 0 {
        let s = format!(
            "Downloaded {}  in  {:.1}s",
            common::format_data_size(summary.dl_bytes),
            summary.dl_duration
        );
        parts.push(s);
    }
    if summary.ul_bytes > 0 {
        let s = format!(
            "Uploaded {}  in  {:.1}s",
            common::format_data_size(summary.ul_bytes),
            summary.ul_duration
        );
        parts.push(s);
    }
    if total > 0 {
        parts.push(format!("Total {}", common::format_data_size(total)));
    }
    parts.push(format!("{elapsed:.1}s"));

    let sep = if nc {
        "  ·  ".to_string()
    } else {
        format!("  {}  ", Colors::muted("·", theme))
    };

    let joined = if term_w < 80 {
        parts.join("\n  ")
    } else {
        parts.join(&sep)
    };

    if nc {
        format!("  {joined}")
    } else {
        format!("  {}", Colors::dimmed(&joined, theme))
    }
}

/// Sustained-to-average ratio at which a raw upload is called bursty.
///
/// Replaying the published four-server data with the band-median estimator (methodology
/// 2.0.0), raw upload read 0.86 to 1.54 times its average (median 1.19) and download 1.03
/// to 1.35; loopback stayed at or below 1.17. At 1.3 the note fires on about 16 % of
/// real-server raw uploads and on none of the loopback runs, so it flags an unusually
/// bursty upload instead of repeating a standing caveat. See benchmarks/RESULTS.md.
const BURSTY_SUSTAINED_RATIO: f64 = 1.3;

/// The sustained label is only true when the headline really is the sustained value,
/// so it uses the same usability rule as the headline selection (finite and positive).
pub(super) fn has_usable_sustained(sustained_bps: Option<f64>) -> bool {
    sustained_bps.is_some_and(|v| v.is_finite() && v > 0.0)
}

/// Explain a raw upload whose sustained headline sits well above its average.
///
/// `sustained` trims stalls by design, so on a stop-and-wait upload with bursty samples it
/// reads the rate while sending, not the rate over the phase. The average is the
/// conservative figure, so it is shown next to the headline. `None` for other transports
/// and directions, which the evidence does not cover, when either figure is missing, and
/// when the headline is not the sustained value (it fell back to the average).
pub(super) fn bursty_upload_note(
    result: &TestResult,
    headline_mbps: f64,
    bytes: bool,
) -> Option<String> {
    if result.transport != "raw_tcp" {
        return None;
    }
    let average = result
        .upload_avg_bps
        .filter(|v| v.is_finite() && *v > 0.0)?;
    let sustained = result.upload_sustained_bps.filter(|v| v.is_finite())?;
    let gap = (headline_mbps * 1_000_000.0 - sustained).abs();
    if !gap.is_finite() || gap > sustained * 0.01 {
        return None;
    }
    let ratio = sustained / average;
    (ratio >= BURSTY_SUSTAINED_RATIO).then(|| {
        format!(
            "Note: upload sustained is {ratio:.1}x the average ({}); samples were bursty, so the average is the more conservative figure.",
            super::ratings::format_speed_plain(average, bytes)
        )
    })
}

pub fn show(result: &TestResult, summary: &Summary) -> Result<(), Error> {
    use std::io::Write;
    let (width, height) = terminal_size::terminal_size_of(std::io::stderr())
        .map(|(width, height)| (width.0 as usize, height.0 as usize))
        .unwrap_or((90, 24));
    std::io::stderr()
        .lock()
        .write_all(render(result, summary, width, height).as_bytes())?;
    Ok(())
}

pub(crate) fn show_ascii(result: &TestResult, summary: &Summary) -> Result<(), Error> {
    use std::io::Write;
    std::io::stderr()
        .lock()
        .write_all(render_plain(result, summary).as_bytes())?;
    Ok(())
}

fn render_plain(result: &TestResult, summary: &Summary) -> String {
    use crate::types::{PhaseResult, PhaseState};
    use std::fmt::Write;
    fn text(value: &str) -> String {
        terminal::sanitize_display_text(value, 120)
            .chars()
            .map(|ch| if ch.is_ascii() { ch } else { '?' })
            .collect()
    }
    fn phase_value(phase: &PhaseResult, skipped: bool, value: Option<String>) -> String {
        if skipped || phase.state == PhaseState::Skipped {
            return phase.reason.as_deref().map_or_else(
                || "skipped".into(),
                |reason| format!("skipped ({})", text(reason)),
            );
        }
        let value = value.unwrap_or_else(|| "unavailable".into());
        match &phase.reason {
            Some(reason) => format!("{value} (degraded: {})", text(reason)),
            None => value,
        }
    }
    let valid = |value: Option<f64>| value.filter(|v| v.is_finite() && *v >= 0.0);
    let speed = |value| valid(value).map(|v| super::ratings::format_speed_plain(v, summary.bytes));
    let mut report = String::from("Test results\nMeasured results\n");
    let _ = writeln!(
        report,
        "Ping latency: {}",
        phase_value(
            &result.phases.ping,
            false,
            valid(result.ping).map(|v| format!("{v:.1} ms"))
        )
    );
    let _ = writeln!(
        report,
        "Download speed: {}",
        phase_value(
            &result.phases.download,
            summary.skipped.download,
            speed(result.download)
        )
    );
    let _ = writeln!(
        report,
        "Upload speed: {}",
        phase_value(
            &result.phases.upload,
            summary.skipped.upload,
            speed(result.upload)
        )
    );
    for (label, value) in [
        ("Jitter", valid(result.jitter).map(|v| format!("{v:.1} ms"))),
        (
            "Packet loss",
            valid(result.packet_loss).map(|v| format!("{v:.1}%")),
        ),
        (
            "Download peak",
            speed(result.download_peak).filter(|_| {
                !summary.skipped.download && result.phases.download.state != PhaseState::Skipped
            }),
        ),
        (
            "Upload peak",
            speed(result.upload_peak).filter(|_| {
                !summary.skipped.upload && result.phases.upload.state != PhaseState::Skipped
            }),
        ),
        (
            "Download latency under load",
            valid(result.latency_download).map(|v| format!("{v:.1} ms")),
        ),
        (
            "Upload latency under load",
            valid(result.latency_upload).map(|v| format!("{v:.1} ms")),
        ),
    ] {
        if let Some(value) = value {
            let _ = writeln!(report, "{label}: {value}");
        }
    }
    let _ = writeln!(
        report,
        "Assessment profile: {} (used for grades and interpretation)",
        summary.profile.name()
    );
    if let Some(grade) = &result.overall_grade {
        let _ = writeln!(report, "Overall grade: {}", text(grade));
    }
    let _ = writeln!(
        report,
        "Server: {} ({})",
        text(&result.server.name),
        text(&result.server.sponsor)
    );
    if let Some(ip) = &result.client_ip {
        let _ = writeln!(report, "Client IP: {}", text(ip));
    }
    let _ = writeln!(report, "Elapsed: {:.1} s", summary.elapsed.as_secs_f64());
    if let Some(interpretation) = super::verdict::verdict(result, summary.profile) {
        let _ = writeln!(report, "Profile interpretation: {}", text(&interpretation));
    }
    report
}

fn render(result: &TestResult, summary: &Summary, term_w: usize, term_h: usize) -> String {
    let skipped = SkipState {
        download: summary.skipped.download
            || result.phases.download.state == crate::types::PhaseState::Skipped,
        upload: summary.skipped.upload
            || result.phases.upload.state == crate::types::PhaseState::Skipped,
    };
    let mut presented = result.clone();
    for value in [
        &mut presented.ping,
        &mut presented.jitter,
        &mut presented.download,
        &mut presented.upload,
    ] {
        *value = value.filter(|value| value.is_finite() && *value >= 0.0);
    }
    if skipped.download {
        presented.download = None;
        presented.download_samples = None;
        presented.download_cv = None;
        presented.latency_download = None;
    }
    if skipped.upload {
        presented.upload = None;
        presented.upload_samples = None;
        presented.upload_cv = None;
        presented.latency_upload = None;
    }
    let result = &presented;
    let mut output = String::new();
    macro_rules! eprintln {
        () => { output.push('\n') };
        ($($arg:tt)*) => {{
            use std::fmt::Write;
            let _ = writeln!(output, $($arg)*);
        }};
    }
    let nc = terminal::no_color() || summary.theme == Theme::Monochrome;
    let theme = summary.theme;
    let gauge_w = if term_w < 68 {
        0
    } else {
        (term_w.saturating_sub(58)).clamp(8, 30)
    };
    let gauge_max = gauge_scale(
        [
            summary.dl_peak_mbps,
            summary.ul_peak_mbps,
            summary.dl_mbps,
            summary.ul_mbps,
        ]
        .into_iter()
        .filter(|value| value.is_finite() && *value >= 0.0)
        .fold(1.0_f64, f64::max),
    );
    let spark_w = if term_w < 68 {
        0
    } else {
        (term_w.saturating_sub(60)).clamp(8, 24)
    };

    let overall_grade = grades::grade_overall(
        result.ping,
        result.jitter,
        result.download,
        result.upload,
        summary.profile,
    );

    // Keep reports within short terminals by dropping secondary blank space.
    let compact_height = term_h < 12;
    // ── Header Panel ──────────────────────────────────────────────────────────
    eprintln!();
    if [result.ping, result.jitter, result.download, result.upload]
        .iter()
        .any(Option::is_some)
    {
        eprintln!(
            "{}",
            boxed_header_titled(
                &overall_grade,
                header_title(result),
                nc,
                theme,
                term_w.saturating_sub(1)
            )
        );
    } else {
        eprintln!("  NETSPEED · assessment unavailable");
    }
    if !compact_height {
        eprintln!();
    }

    // ── Download Block ────────────────────────────────────────────────────────
    let dl_spark = result
        .download_samples
        .as_deref()
        .map(|s| render_sparkline_from_samples(s, spark_w))
        .unwrap_or_default();
    let dl_trend = result
        .download_samples
        .as_deref()
        .map(speed_trend)
        .unwrap_or("→");

    if skipped.download {
        eprintln!("  ↓  Download: — (skipped)");
    } else if result
        .download
        .filter(|v| v.is_finite() && *v >= 0.0)
        .is_none()
        || !summary.dl_mbps.is_finite()
        || summary.dl_mbps < 0.0
    {
        eprintln!("  ↓  Download: unavailable");
    } else {
        eprintln!(
            "{}",
            speed_block(
                "↓",
                if has_usable_sustained(result.download_sustained_bps) {
                    "Download (sustained median of P30-P90 band)"
                } else {
                    "Download"
                },
                summary.dl_mbps,
                Some(summary.dl_peak_mbps),
                gauge_max,
                theme,
                gauge_w,
                &dl_spark,
                dl_trend,
                nc,
                summary.bytes,
            )
        );
    }
    if result.download_confidence == Some(crate::task_runner::Confidence::Low)
        && result.download_termination_reason == Some(crate::transport::TerminationReason::MaxBytes)
        && !skipped.download
    {
        eprintln!("Warning: Download byte cap limited the measurement; confidence is low.");
    }
    if !compact_height {
        eprintln!();
    }

    // ── Upload Block ──────────────────────────────────────────────────────────
    let ul_spark = result
        .upload_samples
        .as_deref()
        .map(|s| render_sparkline_from_samples(s, spark_w))
        .unwrap_or_default();
    let ul_trend = result
        .upload_samples
        .as_deref()
        .map(speed_trend)
        .unwrap_or("→");

    if skipped.upload {
        eprintln!("  ↑  Upload: — (skipped)");
    } else if result
        .upload
        .filter(|v| v.is_finite() && *v >= 0.0)
        .is_none()
        || !summary.ul_mbps.is_finite()
        || summary.ul_mbps < 0.0
    {
        eprintln!("  ↑  Upload: unavailable");
    } else {
        eprintln!(
            "{}",
            speed_block(
                "↑",
                if has_usable_sustained(result.upload_sustained_bps) {
                    "Upload (sustained median of P30-P90 band)"
                } else {
                    "Upload"
                },
                summary.ul_mbps,
                Some(summary.ul_peak_mbps),
                gauge_max,
                theme,
                gauge_w,
                &ul_spark,
                ul_trend,
                nc,
                summary.bytes,
            )
        );
    }
    if result.upload_confidence == Some(crate::task_runner::Confidence::Low)
        && result.upload_termination_reason == Some(crate::transport::TerminationReason::MaxBytes)
        && !skipped.upload
    {
        eprintln!("Warning: Upload byte cap limited the measurement; confidence is low.");
    }
    if !skipped.upload {
        if let Some(note) = bursty_upload_note(result, summary.ul_mbps, summary.bytes) {
            eprintln!("{note}");
        }
    }
    if !compact_height {
        eprintln!();
    }

    // ── Latency Row ───────────────────────────────────────────────────────────
    if let Some(ping) = result.ping.filter(|v| v.is_finite() && *v >= 0.0) {
        eprintln!(
            "{}",
            latency_row(ping, result.jitter, result.packet_loss, nc, theme, term_w)
        );
        if !compact_height {
            eprintln!();
        }
    }

    if result.ping.is_none() {
        if let Some(jitter) = result.jitter.filter(|v| v.is_finite() && *v >= 0.0) {
            eprintln!("  Jitter {jitter:.1} ms");
        }
        if let Some(loss) = result
            .packet_loss
            .filter(|v| v.is_finite() && (0.0..=100.0).contains(v))
        {
            eprintln!("  Packet loss {loss:.1}%");
        }
    }

    for (direction, load, cv) in [
        ("Download", result.latency_download, result.download_cv),
        ("Upload", result.latency_upload, result.upload_cv),
    ] {
        if let Some(load) = load.filter(|v| v.is_finite() && *v >= 0.0) {
            eprintln!("  {direction} load latency {load:.1} ms");
            if let Some(idle) = result.ping.filter(|v| v.is_finite() && *v >= 0.0) {
                let (grade, added) = super::ratings::bufferbloat_grade(load, idle);
                eprintln!(
                    "  Bufferbloat {}",
                    super::ratings::bufferbloat_colorized(grade, added, nc, theme)
                );
            }
        }
        if let Some(cv) = cv.filter(|v| v.is_finite() && *v >= 0.0) {
            eprintln!("  {direction} variation {:.1}%", cv * 100.0);
        }
    }
    eprintln!(
        "  Completed {}",
        terminal::sanitize_display_text(&result.timestamp, term_w.saturating_sub(12))
    );
    // ── Connection Info ───────────────────────────────────────────────────────
    eprintln!("{}", thin_separator(term_w, nc, theme));
    if !compact_height {
        eprintln!();
    }
    eprintln!("{}", connection_info(result, nc, theme, term_w));
    if !compact_height {
        eprintln!();
    }

    // ── Data Summary ──────────────────────────────────────────────────────────
    eprintln!("{}", thin_separator(term_w, nc, theme));
    if !compact_height {
        eprintln!();
    }
    eprintln!("{}", data_summary(summary, nc, theme, term_w));
    if let Some(text) = super::verdict::verdict(result, summary.profile) {
        let title = if nc {
            "Interpretation".to_string()
        } else {
            Colors::header("Interpretation", theme)
        };
        eprintln!("\n  {title}: {text}");
    }
    if !compact_height {
        eprintln!();
    }

    output
        .lines()
        .flat_map(|line| {
            textwrap::wrap(line, term_w.saturating_sub(1).max(1))
                .into_iter()
                .map(|line| console::truncate_str(&line, term_w.saturating_sub(1), "").into_owned())
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary_fixture() -> Summary {
        Summary {
            dl_mbps: 100.0,
            dl_peak_mbps: 110.0,
            dl_bytes: 10_000_000,
            dl_duration: 12.0,
            ul_mbps: 30.0,
            ul_peak_mbps: 35.0,
            ul_bytes: 4_000_000,
            ul_duration: 10.0,
            elapsed: std::time::Duration::from_secs(25),
            profile: UserProfile::PowerUser,
            theme: Theme::Monochrome,
            bytes: false,
            skipped: SkipState::default(),
        }
    }

    #[test]
    fn historical_skips_and_independent_health_metrics_remain_visible() {
        let mut result = TestResult {
            download: Some(0.0),
            jitter: Some(2.0),
            packet_loss: Some(1.0),
            ..TestResult::default()
        };
        result.phases.download = crate::types::PhaseResult::skipped("legacy skipped test");
        let report = render(&result, &summary_fixture(), 80, 24);
        assert!(report.contains("Download: — (skipped)"));
        assert!(report.contains("Jitter 2.0 ms"));
        assert!(report.contains("Packet loss 1.0%"));
        assert!(!report.contains("peak"));
    }

    #[test]
    fn plain_report_preserves_metrics_and_uses_plain_terminal_characters() {
        let mut result = TestResult::default();
        result.server.sponsor = "東京 Fixture".into();
        result.download = Some(100_000_000.0);
        result.upload = Some(30_000_000.0);
        result.phases.upload = crate::types::PhaseResult::skipped("disabled by user");
        result.phases.download =
            crate::types::PhaseResult::for_transfer(&crate::task_runner::TestRunResult {
                attempted_streams: 4,
                failed_streams: 2,
                ..Default::default()
            });
        let report = render_plain(&result, &summary_fixture());
        assert!(report.starts_with("Test results\nMeasured results\nPing latency: unavailable\nDownload speed: 100.00 Mb/s (degraded: 2 of 4 streams failed)\nUpload speed: skipped (disabled by user)\n"));
        result.download = Some(0.0);
        let zero_report = render_plain(&result, &summary_fixture());
        assert!(zero_report.contains("Download speed: 0.00 Mb/s"));
        assert!(
            zero_report
                .contains("Assessment profile: power-user (used for grades and interpretation)")
        );
        assert!(zero_report.contains("Profile interpretation:"));
        assert!(zero_report.is_ascii());
        assert!(!zero_report.contains('\u{1b}'));
        assert!(report.is_ascii());
        assert!(!report.contains('\u{1b}'));
        assert!(report.contains("Download"));
        assert!(report.contains("100.00 Mb/s"));
        assert!(report.contains("Upload"));
        assert!(report.contains("Fixture"));
    }

    /// The note as the default format shows it: the headline is the sustained value.
    fn note_for(result: &TestResult, bytes: bool) -> Option<String> {
        let headline = result.upload_sustained_bps.unwrap_or(f64::NAN) / 1_000_000.0;
        bursty_upload_note(result, headline, bytes)
    }

    fn raw_upload_result(average_bps: f64, sustained_bps: f64) -> TestResult {
        TestResult {
            transport: "raw_tcp".into(),
            upload: Some(average_bps),
            upload_avg_bps: Some(average_bps),
            upload_sustained_bps: Some(sustained_bps),
            ..TestResult::default()
        }
    }

    #[test]
    fn bursty_raw_upload_note_shows_the_average_next_to_the_headline() {
        let note = note_for(&raw_upload_result(1_040_000_000.0, 1_740_000_000.0), false)
            .expect("1.7x the average is bursty");
        assert!(note.contains("1.7x the average"), "{note}");
        assert!(note.contains("1040.00 Mb/s"), "{note}");
        let bytes = note_for(&raw_upload_result(1_040_000_000.0, 1_740_000_000.0), true)
            .expect("units follow the --bytes setting");
        assert!(bytes.contains("MB/s") || bytes.contains("GB/s"), "{bytes}");
    }

    #[test]
    fn bursty_upload_note_needs_the_threshold_raw_transport_and_both_figures() {
        // Below the threshold.
        assert!(note_for(&raw_upload_result(1_000_000_000.0, 1_200_000_000.0), false).is_none());
        // Exactly at the threshold counts.
        assert!(note_for(&raw_upload_result(1_000_000_000.0, 1_300_000_000.0), false).is_some());
        // Other transports are not covered by the evidence.
        let mut http = raw_upload_result(1_000_000_000.0, 1_700_000_000.0);
        http.transport = "http".into();
        assert!(note_for(&http, false).is_none());
        // Missing or unusable figures never produce a note.
        let mut missing = raw_upload_result(1_000_000_000.0, 1_700_000_000.0);
        missing.upload_avg_bps = None;
        assert!(note_for(&missing, false).is_none());
        missing.upload_avg_bps = Some(0.0);
        assert!(note_for(&missing, false).is_none());
        let mut nan = raw_upload_result(1_000_000_000.0, f64::NAN);
        assert!(note_for(&nan, false).is_none());
        nan.upload_sustained_bps = None;
        assert!(note_for(&nan, false).is_none());
    }

    #[test]
    fn bursty_upload_note_is_silent_when_the_headline_is_not_the_sustained_value() {
        // A headline that fell back to the average is not the sustained value.
        let result = raw_upload_result(1_040_000_000.0, 1_740_000_000.0);
        assert!(bursty_upload_note(&result, 1_040.0, false).is_none());
        assert!(bursty_upload_note(&result, f64::NAN, false).is_none());
        assert!(bursty_upload_note(&result, 1_740.0, false).is_some());
    }

    #[test]
    fn dashboard_prints_the_bursty_upload_note_unless_upload_was_skipped() {
        let result = raw_upload_result(1_040_000_000.0, 1_740_000_000.0);
        let mut summary = summary_fixture();
        summary.ul_mbps = 1_740.0;
        let report = render(&result, &summary, 100, 40);
        assert!(report.contains("1.7x the average"), "{report}");
        let mut skipped = summary;
        skipped.skipped.upload = true;
        let report = render(&result, &skipped, 100, 40);
        assert!(!report.contains("the average"), "{report}");
    }

    fn labelled_fixture(average_bps: f64, sustained: Option<f64>) -> (TestResult, Summary) {
        let result = TestResult {
            transport: "raw_tcp".into(),
            download: Some(average_bps),
            download_avg_bps: Some(average_bps),
            download_sustained_bps: sustained,
            upload: Some(average_bps),
            upload_avg_bps: Some(average_bps),
            upload_sustained_bps: sustained,
            ..TestResult::default()
        };
        let headline = sustained
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(average_bps)
            / 1_000_000.0;
        let mut summary = summary_fixture();
        summary.dl_mbps = headline;
        summary.ul_mbps = headline;
        (result, summary)
    }

    #[test]
    fn dashboard_labels_the_sustained_headline_in_both_directions() {
        let (result, summary) = labelled_fixture(1_000_000_000.0, Some(1_700_000_000.0));
        let report = render(&result, &summary, 100, 40);
        assert_eq!(
            report.matches("(sustained median of P30-P90 band)").count(),
            2,
            "{report}"
        );
        assert!(report.contains("1.70 Gb/s"), "{report}");
        assert!(
            report.contains("1.7x the average (1000.00 Mb/s)"),
            "{report}"
        );
    }

    #[test]
    fn dashboard_falls_back_to_a_plain_average_label_without_usable_sustained() {
        for sustained in [None, Some(0.0), Some(f64::NAN), Some(f64::INFINITY)] {
            let (result, summary) = labelled_fixture(1_000_000_000.0, sustained);
            let report = render(&result, &summary, 100, 40);
            assert!(!report.contains("(sustained "), "{sustained:?}: {report}");
            assert!(report.contains("1.00 Gb/s"), "{sustained:?}: {report}");
        }
    }

    #[test]
    fn byte_rate_uses_byte_units() {
        assert_eq!(format_rate(100.0, true), "12.5 MB/s");
        assert_eq!(format_rate(0.5, true), "62.5 KB/s");
        assert_eq!(format_rate(100.0, false), "100.0 Mb/s");
    }

    #[test]
    fn narrow_speed_block_omits_gauge_and_keeps_value() {
        let block = speed_block(
            "↓",
            "Download",
            125.0,
            Some(140.0),
            500.0,
            Theme::Dark,
            0,
            "",
            "→",
            true,
            false,
        );
        assert!(block.contains("125.0 Mb/s"));
        assert!(!block.contains('█'));
    }

    #[test]
    fn metadata_sanitizer_removes_control_sequences_and_truncates_by_width() {
        let text = sanitize_metadata("East\u{1b}[31m\n東京 Server", 8);
        assert!(!text.contains('\u{1b}'));
        assert!(!text.contains('\n'));
        assert!(console::measure_text_width(&text) <= 8);
    }

    #[test]
    fn sparkline_does_not_force_chart_into_narrow_layout() {
        assert!(render_sparkline_from_samples(&[1.0, 2.0, 3.0], 0).is_empty());
    }

    #[test]
    fn header_layout_fits_supported_terminal_widths() {
        for grade in [
            LetterGrade::APlus,
            LetterGrade::A,
            LetterGrade::AMinus,
            LetterGrade::BPlus,
            LetterGrade::B,
            LetterGrade::BMinus,
            LetterGrade::CPlus,
            LetterGrade::C,
            LetterGrade::CMinus,
            LetterGrade::D,
            LetterGrade::F,
        ] {
            for width in [0, 1, 12, 23, 24, 39, 40, 59, 60, 79, 80, 119, 120] {
                for theme in [
                    Theme::Dark,
                    Theme::Light,
                    Theme::HighContrast,
                    Theme::Monochrome,
                ] {
                    for nc in [true, false] {
                        let header = boxed_header(&grade, nc, theme, width);
                        let widths: Vec<_> =
                            header.lines().map(console::measure_text_width).collect();
                        assert!(
                            widths.iter().all(|&line| line <= width),
                            "{width}: {header}"
                        );
                        if width >= 24 {
                            assert_eq!(widths, vec![width.min(80); 3], "{header}");
                            assert!(console::strip_ansi_codes(&header).contains(&format!(
                                "{} · {}",
                                grade.as_str(),
                                grade.score() as u32
                            )));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn narrow_latency_layout_stacks_metrics_without_overflow() {
        let row = latency_row(18.2, Some(2.4), Some(0.1), true, Theme::Dark, 40);
        assert_eq!(row.lines().count(), 3);
        for line in row.lines() {
            assert!(console::measure_text_width(line) <= 40);
        }
    }

    #[test]
    fn narrow_data_summary_wraps_each_metric() {
        let mut summary = summary_fixture();
        let text = data_summary(&summary, true, Theme::Monochrome, 60);
        assert!(text.lines().count() > 1);
        for line in text.lines() {
            assert!(console::measure_text_width(line) <= 60);
        }
        let mut result = TestResult::default();
        result.server.sponsor = "東京 Server with a very long sponsor name".into();
        result.download = Some(100_000_000.0);
        result.upload = Some(30_000_000.0);
        for theme in [
            Theme::Dark,
            Theme::Light,
            Theme::HighContrast,
            Theme::Monochrome,
        ] {
            summary.theme = theme;
            for width in [40, 60, 80, 120] {
                for height in [4, 8, 24] {
                    let report = render(&result, &summary, width, height);
                    assert!(report.contains("Download"));
                    assert!(report.contains("Upload"));
                    for line in report.lines() {
                        assert!(
                            console::measure_text_width(line) < width,
                            "{width} columns: {line:?}"
                        );
                    }
                }
            }
        }
    }
}
