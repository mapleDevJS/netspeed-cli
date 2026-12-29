// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Output section formatters for detailed test results.

use crate::common;
use crate::terminal;
use crate::theme::{Colors, Theme};
use crate::types::{Server, TestResult};
use owo_colors::OwoColorize;

use super::ratings::{
    bufferbloat_colorized, bufferbloat_grade, colorize_rating, degradation_str, ping_rating,
    speed_rating_mbps,
};

// ── Tabular Column Widths ────────────────────────────────────────────────────
const LATENCY_WIDTH: usize = 10; // "    12.1 ms"
const JITTER_WIDTH: usize = 10; // "     1.5 ms"
const LOSS_WIDTH: usize = 8; // "     0.0%"
const DATA_SIZE_WIDTH: usize = 10; // "    15.0 MB"
const DURATION_WIDTH: usize = 8; // "    30.5s"

fn format_speed_value(bps: f64, bytes: bool) -> String {
    if !bps.is_finite() || bps < 0.0 {
        return "unavailable".to_string();
    }
    let (value, unit) = if bytes {
        let bytes_per_second = bps / 8.0;
        if bytes_per_second >= 1_000_000_000.0 {
            (bytes_per_second / 1_000_000_000.0, "GB/s")
        } else if bytes_per_second >= 1_000_000.0 {
            (bytes_per_second / 1_000_000.0, "MB/s")
        } else if bytes_per_second >= 1_000.0 {
            (bytes_per_second / 1_000.0, "KB/s")
        } else {
            (bytes_per_second, "B/s")
        }
    } else if bps >= 1_000_000_000.0 {
        (bps / 1_000_000_000.0, "Gb/s")
    } else if bps >= 1_000_000.0 {
        (bps / 1_000_000.0, "Mb/s")
    } else if bps >= 1_000.0 {
        (bps / 1_000.0, "Kb/s")
    } else {
        (bps, "b/s")
    };
    format!("{value:>8.2} {unit}")
}

// ── Layout Mode ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutMode {
    Compact,
    Standard,
    Expanded,
}

impl LayoutMode {
    #[must_use]
    pub fn detect() -> Self {
        let width = crate::common::get_terminal_width().unwrap_or(100);
        if width < 80 {
            Self::Compact
        } else if width < 100 {
            Self::Standard
        } else {
            Self::Expanded
        }
    }
}

/// Build a section header with consistent formatting.
fn section_header(title: &str, nc: bool, theme: Theme) -> String {
    if nc {
        format!("\n  ◈ {title}")
    } else {
        format!(
            "\n  {} {}",
            Colors::muted("◈", theme),
            Colors::header(title, theme)
        )
    }
}

fn build_skipped_line(label: &str, nc: bool) -> String {
    if nc {
        format!("  {label:>14}:   — (skipped)")
    } else {
        format!(
            "  {:>14}:   {}",
            label.dimmed(),
            "— (skipped)".bright_black()
        )
    }
}

fn build_speed_section(label: &str, speed_bps: f64, bytes: bool, nc: bool, theme: Theme) -> String {
    let speed_tabular = format_speed_value(speed_bps, bytes);
    let rating = colorize_rating(speed_rating_mbps(speed_bps / 1_000_000.0), nc, theme);
    if nc {
        format!("  {label:>14}:   {speed_tabular}  {rating}")
    } else {
        // Pad label first, then colorize (ANSI-safe alignment)
        let lbl = Colors::dimmed(&format!("{label:>14}"), theme);
        // Colorize after padding to keep labels aligned.
        let speed_col = if label == "Download" {
            Colors::info(&speed_tabular, theme)
        } else {
            Colors::header(&speed_tabular, theme)
        };
        format!("  {lbl}:   {speed_col}  {rating}")
    }
}

fn build_peak_line(peak_bps: f64, bytes: bool, nc: bool, theme: Theme) -> String {
    let peak_tabular = format_speed_value(peak_bps, bytes);
    if nc {
        format!("  {:>14}:   {peak_tabular}", "Peak (1s avg)")
    } else {
        let lbl = Colors::dimmed(&format!("{:>14}", "Peak (1s avg)"), theme);
        let peak = Colors::dimmed(peak_tabular.trim(), theme);
        format!("  {lbl}:   {peak}")
    }
}

fn build_latency_load_line(
    lat_load: f64,
    idle_ping: Option<f64>,
    nc: bool,
    theme: Theme,
) -> String {
    let degradation = degradation_str(lat_load, idle_ping, nc, theme);
    let lat_val = common::format_latency_tabular(lat_load, LATENCY_WIDTH);
    if nc {
        format!("  {:>14}:   {lat_val}{degradation}", "Latency (load)")
    } else {
        let lbl = Colors::dimmed(&format!("{:>14}", "Latency (load)"), theme);
        format!(
            "  {lbl}:   {}{degradation}",
            Colors::warn(lat_val.trim(), theme),
        )
    }
}

#[must_use]
pub fn build_latency_section(result: &TestResult, nc: bool, theme: Theme) -> String {
    let Some(ping) = result.ping else {
        return String::new();
    };

    let mut lines = Vec::new();

    let rating_str = colorize_rating(ping_rating(ping), nc, theme);
    let latency_val = common::format_latency_tabular(ping, LATENCY_WIDTH);
    if nc {
        lines.push(format!(
            "  {:>14}:   {latency_val}  ({rating_str})",
            "Latency"
        ));
    } else {
        let lbl = Colors::dimmed(&format!("{:>14}", "Latency"), theme);
        lines.push(format!(
            "  {lbl}:   {}  {rating_str}",
            Colors::info(latency_val.trim(), theme),
        ));
    }

    if let Some(jitter) = result.jitter {
        let jitter_val = common::format_jitter_tabular(jitter, JITTER_WIDTH);
        if nc {
            lines.push(format!("  {:>14}:   {jitter_val}", "Jitter"));
        } else {
            let lbl = Colors::dimmed(&format!("{:>14}", "Jitter"), theme);
            lines.push(format!("  {lbl}:   {jitter_val}"));
        }
    }

    if let Some(loss) = result.packet_loss {
        let loss_str = if nc || terminal::no_emoji() {
            common::format_loss_tabular(loss, LOSS_WIDTH)
        } else {
            let loss_val = common::format_loss_tabular(loss, LOSS_WIDTH);
            if loss == 0.0 {
                Colors::good(loss_val.trim(), theme)
            } else if loss < 1.0 {
                Colors::warn(loss_val.trim(), theme)
            } else {
                Colors::bad(loss_val.trim(), theme)
            }
        };
        if nc {
            lines.push(format!("  {:>14}:   {loss_str}", "Packet Loss"));
        } else {
            let lbl = Colors::dimmed(&format!("{:>14}", "Packet Loss"), theme);
            lines.push(format!("  {lbl}:   {loss_str}"));
        }
    }

    if let (Some(lat_dl), Some(lat_ul)) = (result.latency_download, result.latency_upload) {
        let max_load = lat_dl.max(lat_ul);
        let (grade, added) = bufferbloat_grade(max_load, result.ping.unwrap_or(0.0));
        let display = bufferbloat_colorized(grade, added, nc, theme);
        if nc {
            lines.push(format!("  {:>14}:   {display}", "Bufferbloat"));
        } else {
            let lbl = Colors::dimmed(&format!("{:>14}", "Bufferbloat"), theme);
            lines.push(format!("  {lbl}:   {display}"));
        }
    }

    lines.join("\n")
}

pub fn format_latency_section(result: &TestResult, nc: bool, theme: Theme) {
    let output = build_latency_section(result, nc, theme);
    if !output.is_empty() {
        eprintln!("{output}");
    }
}

#[must_use]
pub fn build_download_section(
    result: &TestResult,
    bytes: bool,
    nc: bool,
    skipped: bool,
    theme: Theme,
) -> String {
    let Some(dl) = result.download else {
        if skipped {
            return build_skipped_line("Download", nc);
        }
        return String::new();
    };

    let mut lines = Vec::new();
    lines.push(build_speed_section("Download", dl, bytes, nc, theme));

    if let Some(peak) = result.download_peak {
        lines.push(build_peak_line(peak, bytes, nc, theme));
    }

    if let Some(lat_dl) = result.latency_download {
        lines.push(build_latency_load_line(lat_dl, result.ping, nc, theme));
    }

    if let Some(cv) = result.download_cv {
        let cv_pct = cv * 100.0;
        let stability = if cv_pct < 5.0 {
            "stable"
        } else if cv_pct < 15.0 {
            "variable"
        } else {
            "unstable"
        };
        if nc {
            lines.push(format!(
                "  {:>14}:   ±{cv_pct:.1}% ({stability})",
                "Variance"
            ));
        } else {
            let lbl = Colors::dimmed(&format!("{:>14}", "Variance"), theme);
            let cv_display = format!("{cv_pct:.1}");
            let cv_color = if cv_pct < 5.0 {
                Colors::good(&cv_display, theme)
            } else if cv_pct < 15.0 {
                Colors::warn(&cv_display, theme)
            } else {
                Colors::bad(&cv_display, theme)
            };
            lines.push(format!("  {lbl}:   ±{}% ({stability})", cv_color));
        }
    }

    lines.join("\n")
}

pub fn format_download_section(
    result: &TestResult,
    bytes: bool,
    nc: bool,
    skipped: bool,
    theme: Theme,
) {
    let output = build_download_section(result, bytes, nc, skipped, theme);
    if !output.is_empty() {
        eprintln!("{output}");
    }
}

#[must_use]
pub fn build_upload_section(
    result: &TestResult,
    bytes: bool,
    nc: bool,
    skipped: bool,
    theme: Theme,
) -> String {
    let Some(ul) = result.upload else {
        if skipped {
            return build_skipped_line("Upload", nc);
        }
        return String::new();
    };

    let mut lines = Vec::new();
    lines.push(build_speed_section("Upload", ul, bytes, nc, theme));

    if let Some(peak) = result.upload_peak {
        lines.push(build_peak_line(peak, bytes, nc, theme));
    }

    if let Some(lat_ul) = result.latency_upload {
        lines.push(build_latency_load_line(lat_ul, result.ping, nc, theme));
    }

    if let Some(cv) = result.upload_cv {
        let cv_pct = cv * 100.0;
        let stability = if cv_pct < 5.0 {
            "stable"
        } else if cv_pct < 15.0 {
            "variable"
        } else {
            "unstable"
        };
        if nc {
            lines.push(format!(
                "  {:>14}:   ±{cv_pct:.1}% ({stability})",
                "Variance"
            ));
        } else {
            let lbl = Colors::dimmed(&format!("{:>14}", "Variance"), theme);
            let cv_display = format!("{cv_pct:.1}");
            let cv_color = if cv_pct < 5.0 {
                Colors::good(&cv_display, theme)
            } else if cv_pct < 15.0 {
                Colors::warn(&cv_display, theme)
            } else {
                Colors::bad(&cv_display, theme)
            };
            lines.push(format!("  {lbl}:   ±{}% ({stability})", cv_color));
        }
    }

    if let (Some(dl), Some(ul)) = (result.download, result.upload) {
        let ratio = if ul > 0.0 { dl / ul } else { f64::INFINITY };
        if nc {
            lines.push(format!("  {:>14}:   {:.2}x", "UL/DL Ratio", ratio));
        } else {
            let lbl = Colors::dimmed(&format!("{:>14}", "UL/DL Ratio"), theme);
            let label = if ratio > 1.5 {
                "download-heavy"
            } else if ratio < 0.67 {
                "upload-favored"
            } else {
                "balanced"
            };
            let text = format!("{ratio:.2}x {label}");
            let ratio_col = if ratio > 1.5 {
                Colors::warn(&text, theme)
            } else if ratio < 0.67 {
                Colors::info(&text, theme)
            } else {
                Colors::good(&text, theme)
            };
            lines.push(format!("  {lbl}:   {ratio_col}"));
        }
    }

    lines.join("\n")
}

pub fn format_upload_section(
    result: &TestResult,
    bytes: bool,
    nc: bool,
    skipped: bool,
    theme: Theme,
) {
    let output = build_upload_section(result, bytes, nc, skipped, theme);
    if !output.is_empty() {
        eprintln!("{output}");
    }
}

#[must_use]
pub fn build_connection_info(result: &TestResult, nc: bool, theme: Theme) -> String {
    let dist = common::format_distance(result.server.distance);
    let sponsor = terminal::sanitize_display_text(&result.server.sponsor, 40);
    let server_name = terminal::sanitize_display_text(&result.server.name, 40);
    let country = terminal::sanitize_display_text(&result.server.country, 32);
    let mut lines = Vec::new();

    lines.push(section_header("CONNECTION INFO", nc, theme));

    if let Some(probe) = &result.probe {
        // A Probe has no location; show what was measured instead of a guessed place.
        let target = terminal::sanitize_display_text(&probe.url, 48);
        let version = terminal::sanitize_display_text(&probe.version, 16);
        if nc {
            lines.push(format!(
                "  {:>16}:   {} ({})",
                "Server", sponsor, server_name
            ));
            lines.push(format!(
                "  {:>16}:   {target}  (probe v{version}; path to this Probe only)",
                "Target"
            ));
        } else {
            let server_lbl = Colors::dimmed(&format!("{:>16}", "Server"), theme);
            lines.push(format!(
                "  {server_lbl}:   {} ({})",
                Colors::bold(&sponsor, theme),
                server_name
            ));
            let target_lbl = Colors::dimmed(&format!("{:>16}", "Target"), theme);
            lines.push(format!(
                "  {target_lbl}:   {target}  (probe v{version}; path to this Probe only)"
            ));
        }
    } else if nc {
        lines.push(format!(
            "  {:>16}:   {} ({})",
            "Server", sponsor, server_name
        ));
        lines.push(format!("  {:>16}:   {}  ({dist})", "Location", country));
    } else {
        let server_lbl = Colors::dimmed(&format!("{:>16}", "Server"), theme);
        lines.push(format!(
            "  {server_lbl}:   {} ({})",
            Colors::bold(&sponsor, theme),
            server_name
        ));
        let loc_lbl = Colors::dimmed(&format!("{:>16}", "Location"), theme);
        lines.push(format!("  {loc_lbl}:   {}  ({dist})", country));
    }

    if let Some(ip) = &result.client_ip {
        let ip = terminal::sanitize_display_text(ip, 40);
        if nc {
            lines.push(format!("  {:>16}:   {ip}", "Client IP"));
        } else {
            let ip_lbl = Colors::dimmed(&format!("{:>16}", "Client IP"), theme);
            lines.push(format!("  {ip_lbl}:   {ip}"));
        }
    }

    lines.join("\n")
}

pub fn format_connection_info(result: &TestResult, nc: bool, theme: Theme) {
    eprintln!("{}", build_connection_info(result, nc, theme));
}

#[must_use]
pub fn build_test_summary(
    dl_bytes: u64,
    ul_bytes: u64,
    dl_duration: f64,
    ul_duration: f64,
    nc: bool,
    theme: Theme,
) -> String {
    let mut lines = Vec::new();

    lines.push(section_header("TEST SUMMARY", nc, theme));

    if dl_bytes > 0 {
        let size_val = common::format_data_size_tabular(dl_bytes, DATA_SIZE_WIDTH);
        let dur_val = common::format_duration_tabular(dl_duration, DURATION_WIDTH);
        let dur_display = if nc {
            dur_val
        } else {
            dur_val.dimmed().to_string()
        };
        lines.push(format!(
            "  {:>14}:   {size_val} in {dur_display}",
            "Download"
        ));
    }
    if ul_bytes > 0 {
        let size_val = common::format_data_size_tabular(ul_bytes, DATA_SIZE_WIDTH);
        let dur_val = common::format_duration_tabular(ul_duration, DURATION_WIDTH);
        let dur_display = if nc {
            dur_val
        } else {
            dur_val.dimmed().to_string()
        };
        lines.push(format!("  {:>14}:   {size_val} in {dur_display}", "Upload"));
    }
    let total = dl_bytes + ul_bytes;
    let total_dur = dl_duration + ul_duration;
    if total > 0 {
        let size_val = common::format_data_size_tabular(total, DATA_SIZE_WIDTH);
        let dur_val = common::format_duration_tabular(total_dur, DURATION_WIDTH);
        let size_display = if nc {
            size_val
        } else {
            size_val.bold().to_string()
        };
        let dur_display = if nc {
            dur_val
        } else {
            dur_val.dimmed().to_string()
        };
        lines.push(format!(
            "  {:>14}:   {size_display} in {dur_display}",
            "Total"
        ));
    }

    lines.join("\n")
}

pub fn format_test_summary(
    dl_bytes: u64,
    ul_bytes: u64,
    dl_duration: f64,
    ul_duration: f64,
    nc: bool,
    theme: Theme,
) {
    eprintln!(
        "{}",
        build_test_summary(dl_bytes, ul_bytes, dl_duration, ul_duration, nc, theme)
    );
}

#[must_use]
pub fn build_footer(timestamp: &str, nc: bool, theme: Theme) -> String {
    let human_ts = {
        let date = timestamp.get(..10).unwrap_or(timestamp);
        let time = timestamp.get(11..16).unwrap_or("");
        if time.is_empty() {
            timestamp.to_string()
        } else {
            format!("{date}  {time} UTC")
        }
    };
    let methodology = format!("v{}", crate::methodology::METHODOLOGY_VERSION);
    if nc {
        format!("\n  Completed at: {human_ts}\n  Methodology: {methodology}")
    } else {
        format!(
            "\n  {} {}\n  {} {}",
            "Completed at:".dimmed(),
            Colors::muted(&human_ts, theme),
            "Methodology:".dimmed(),
            Colors::muted(&methodology, theme),
        )
    }
}

pub fn format_footer(timestamp: &str, nc: bool, theme: Theme) {
    eprintln!("{}", build_footer(timestamp, nc, theme));
}

#[must_use]
pub fn build_elapsed_time(elapsed: std::time::Duration, nc: bool, theme: Theme) -> String {
    let secs = elapsed.as_secs_f64();
    let time_val = common::format_duration_tabular(secs, DURATION_WIDTH);
    if nc {
        format!("\n  Total time: {time_val}")
    } else {
        format!(
            "\n  {} {}",
            "Total time:".dimmed(),
            Colors::info(time_val.trim(), theme)
        )
    }
}

pub fn format_elapsed_time(elapsed: std::time::Duration, nc: bool, theme: Theme) {
    eprintln!("{}", build_elapsed_time(elapsed, nc, theme));
}

/// Format a list of available servers.
#[must_use]
pub fn build_list(servers: &[Server], theme: Theme) -> String {
    let nc = terminal::no_color() || theme == Theme::Monochrome;

    let (max_id_len, max_sponsor_len, max_name_len) =
        servers
            .iter()
            .fold((3, 7, 24), |(max_id, max_sponsor, max_name), s| {
                let name_len = s.name.len() + s.country.len() + 3;
                (
                    max_id.max(s.id.len()),
                    max_sponsor.max(s.sponsor.len()),
                    max_name.max(name_len),
                )
            });

    let idw = max_id_len.max(3);
    let sw = max_sponsor_len.max(7);
    let nw = max_name_len.max(24);

    let mut lines = Vec::new();

    if nc {
        lines.push(String::from("\n  AVAILABLE SERVERS"));
    } else {
        lines.push(format!(
            "\n  {}",
            Colors::header("AVAILABLE SERVERS", theme)
        ));
    }

    if nc {
        lines.push(format!(
            "  {:<idw$}  {:<sw$}  {:<nw$}  {:>10}",
            "ID", "Sponsor", "Name (Country)", "Distance"
        ));
    } else {
        lines.push(format!(
            "  {:<idw$}  {:<sw$}  {:<nw$}  {:>10}",
            Colors::dimmed("ID", theme),
            Colors::dimmed("Sponsor", theme),
            Colors::dimmed("Name (Country)", theme),
            Colors::dimmed("Distance", theme),
        ));
    }

    if nc {
        lines.push(format!(
            "  {:->idw$}  {:->sw$}  {:->nw$}  {:->10}",
            "", "", "", ""
        ));
    } else {
        lines.push(format!(
            "  {:->idw$}  {:->sw$}  {:->nw$}  {:->10}",
            "",
            "",
            "",
            Colors::dimmed("", theme),
        ));
    }

    for server in servers {
        let dist = common::format_distance(server.distance);
        let id = terminal::sanitize_display_text(&server.id, 12);
        let sponsor = terminal::sanitize_display_text(&server.sponsor, 24);
        let name = terminal::sanitize_display_text(&server.name, 22);
        let country = terminal::sanitize_display_text(&server.country, 16);
        let name_country = format!("{name} ({country})");
        let id = console::pad_str(&id, idw, console::Alignment::Left, Some("…"));
        let sponsor_plain = console::pad_str(&sponsor, sw, console::Alignment::Left, Some("…"));
        let name_country = console::pad_str(&name_country, 24, console::Alignment::Left, Some("…"));
        if nc {
            lines.push(format!(
                "  {id}  {sponsor_plain}  {name_country}  {dist:>10}"
            ));
        } else {
            let sponsor_colored = Colors::bold(&sponsor, theme);
            let sponsor_colored =
                console::pad_str(&sponsor_colored, sw, console::Alignment::Left, Some("…"));
            lines.push(format!(
                "  {id}  {sponsor_colored}  {name_country}  {}",
                console::pad_str(&dist, 10, console::Alignment::Right, None)
            ));
        }
    }

    lines.join("\n")
}

/// Format a list of available servers.
///
/// # Errors
///
/// This function does not currently return errors, but the signature is
/// `Result` for future extensibility.
pub fn format_list(servers: &[Server], theme: Theme) -> Result<(), std::io::Error> {
    eprintln!("{}", build_list(servers, theme));
    Ok(())
}

#[cfg(test)]
mod presentation_tests {
    use super::format_speed_value;

    #[test]
    fn detailed_rate_respects_byte_mode_and_invalid_values() {
        assert!(format_speed_value(80_000_000.0, true).contains("10.00 MB/s"));
        assert!(format_speed_value(80_000_000.0, false).contains("80.00 Mb/s"));
        assert_eq!(format_speed_value(f64::NAN, false), "unavailable");
    }
}
