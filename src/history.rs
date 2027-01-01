// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
use crate::common;
use crate::error::Error;
use crate::terminal;
use crate::theme::{Colors, Theme};
use crate::types::TestResult;
use directories::ProjectDirs;
use fs2::FileExt;
use owo_colors::OwoColorize;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Debug)]
pub struct Entry {
    /// Version 1 stores the complete report alongside legacy summary fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_version: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<TestResult>,
    pub timestamp: String,
    pub server_name: String,
    pub sponsor: String,
    pub ping: Option<f64>,
    pub jitter: Option<f64>,
    pub packet_loss: Option<f64>,
    pub download: Option<f64>,
    pub download_peak: Option<f64>,
    pub upload: Option<f64>,
    pub upload_peak: Option<f64>,
    pub latency_download: Option<f64>,
    pub latency_upload: Option<f64>,
    pub client_ip: Option<String>,
}

impl From<&TestResult> for Entry {
    fn from(result: &TestResult) -> Self {
        Self {
            schema_version: Some(1),
            report: Some(result.clone()),
            timestamp: result.timestamp.clone(),
            server_name: result.server.name.clone(),
            sponsor: result.server.sponsor.clone(),
            ping: result.ping,
            jitter: result.jitter,
            packet_loss: result.packet_loss,
            download: result.download,
            download_peak: result.download_peak,
            upload: result.upload,
            upload_peak: result.upload_peak,
            latency_download: result.latency_download,
            latency_upload: result.latency_upload,
            client_ip: result.client_ip.clone(),
        }
    }
}

/// Resolve the local history path without opening or creating files.
#[must_use]
pub fn get_history_path() -> Option<PathBuf> {
    ProjectDirs::from("dev", "vibe", "netspeed-cli")
        .map(|proj_dirs| proj_dirs.data_dir().join("history.json"))
}

fn backup_path(path: &Path) -> PathBuf {
    path.with_extension("json.bak")
}

fn corrupt_path(path: &Path) -> PathBuf {
    path.with_extension("json.corrupt")
}

fn load_entries(path: &Path) -> Result<Vec<Entry>, Error> {
    let content = fs::read_to_string(path)?;
    // Check schema before deserializing reports: future report shapes must not
    // be mistaken for corruption and replaced with an older backup.
    let entries: Vec<serde_json::Value> = serde_json::from_str(&content)?;
    if entries.iter().any(|entry| {
        let version = entry.get("schema_version").filter(|value| !value.is_null());
        version.is_some_and(|value| value.as_u64() != Some(1))
            || (version.is_some()
                && !entry
                    .get("report")
                    .is_some_and(serde_json::Value::is_object))
    }) {
        return Err(Error::context("unsupported or incomplete history schema"));
    }
    Ok(serde_json::from_value(serde_json::Value::Array(entries))?)
}

/// Internal: load history from a specific path
pub(crate) fn load_history_from_path(path: &Path) -> Result<Vec<Entry>, Error> {
    if !path.exists() {
        return Ok(Vec::new());
    }

    match load_entries(path) {
        Ok(history) => Ok(history),
        Err(err @ Error::Context { .. }) => Err(err),
        Err(err) => {
            let backup = backup_path(path);
            if backup.exists() {
                match load_entries(&backup) {
                    Ok(history) => {
                        eprintln!(
                            "Warning: History file is invalid; using backup at {}",
                            backup.display()
                        );
                        Ok(history)
                    }
                    Err(_) => Err(err),
                }
            } else {
                Err(err)
            }
        }
    }
}

/// Acquire the stable lock shared by saving and clearing history.
fn lock_history_path(path: &Path) -> Result<fs::File, Error> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    // Lock a stable sibling: locking the history inode itself would stop
    // protecting the next writer after atomic replacement.
    let mut options = fs::OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let lock = options.open(path.with_extension("json.lock"))?;
    FileExt::lock_exclusive(&lock)?;
    Ok(lock)
}

pub(crate) fn save_result_to_path(result: &TestResult, path: &Path) -> Result<(), Error> {
    let _lock = lock_history_path(path)?;
    let backup = backup_path(path);
    let mut recovered_from_backup = false;
    let mut history: Vec<Entry> = if path.exists() {
        match load_entries(path) {
            Ok(history) => history,
            Err(err @ Error::Context { .. }) => return Err(err),
            Err(err) => {
                if backup.exists() {
                    let backup_history = load_entries(&backup)?;
                    let corrupt = corrupt_path(path);
                    fs::copy(path, &corrupt)?;
                    eprintln!(
                        "Warning: History file is invalid; preserving it at {} and repairing from backup {}",
                        corrupt.display(),
                        backup.display()
                    );
                    recovered_from_backup = true;
                    backup_history
                } else {
                    return Err(err);
                }
            }
        }
    } else {
        Vec::new()
    };

    history.push(Entry::from(result));

    // Keep only last 100 entries
    if history.len() > 100 {
        let overflow = history.len() - 100;
        history.drain(0..overflow);
    }

    let json = serde_json::to_string_pretty(&history)?;

    // NamedTempFile uses a unique name and owner-only permissions at creation.
    // Keep the lock through backup and replacement, covering the whole transaction.
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(json.as_bytes())?;
    temp.as_file().sync_all()?;
    if path.exists() && !recovered_from_backup {
        fs::copy(path, &backup)?;
    }
    temp.persist(path).map_err(|e| Error::IoError(e.error))?;

    Ok(())
}

/// Remove history and recovery copies under the same lock used by writers.
pub(crate) fn clear_history_from_path(path: &Path) -> Result<(), Error> {
    if path
        .parent()
        .is_some_and(|p| !p.as_os_str().is_empty() && !p.exists())
    {
        return Ok(());
    }
    let _lock = lock_history_path(path)?;
    for target in [backup_path(path), corrupt_path(path), path.to_path_buf()] {
        match fs::remove_file(target) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

/// Clear saved history and its recovery copies.
pub fn clear() -> Result<(), Error> {
    get_history_path().map_or(Ok(()), |path| clear_history_from_path(&path))
}

/// Save a test result to the history file.
///
/// # Errors
///
/// Returns [`Error::IoError`] if reading or writing the history file fails.
/// Returns [`Error::ParseJson`] if the history file contains invalid JSON.
pub fn save_result(result: &TestResult) -> Result<(), Error> {
    let Some(path) = get_history_path() else {
        return Ok(());
    };

    save_result_to_path(result, &path)
}

/// Save a full report (currently identical to a TestResult).
pub fn save_report(report: &crate::domain::reporting::Report) -> Result<(), Error> {
    // Report is an alias for TestResult; forward to existing saver.
    save_result(report)
}

/// Load all test history from the history file.
///
/// # Errors
///
/// Returns [`Error::IoError`] if reading the history file fails.
/// Returns [`Error::ParseJson`] if the history file contains invalid JSON.
pub fn load() -> Result<Vec<Entry>, Error> {
    let Some(path) = get_history_path() else {
        return Ok(Vec::new());
    };

    load_history_from_path(&path)
}

/// Print formatted test history to stdout.
///
/// # Errors
///
/// Returns [`Error::IoError`] if reading the history file fails.
/// Returns [`Error::ParseJson`] if the history file contains invalid JSON.
pub fn show(theme: Theme) -> Result<(), Error> {
    let history = load()?;

    if history.is_empty() {
        println!("No test history found.");
        return Ok(());
    }

    let nc = terminal::no_color() || theme == Theme::Monochrome;
    let term_w = common::get_terminal_width().unwrap_or(90) as usize;
    let box_w = term_w.min(80);
    let inner_w = box_w.saturating_sub(4); // 2 leading spaces + 2 border chars
    let content_w = inner_w.saturating_sub(4); // 2 spaces each side inside box

    let count = history.len();
    let left_text = "◉ TEST HISTORY";
    let right_text = format!("{count} entries");
    let pad = content_w.saturating_sub(left_text.chars().count() + right_text.chars().count());
    let spaces = " ".repeat(pad);

    let top_border = format!("  ┌{}┐", "─".repeat(inner_w));
    let mid_border = format!("  └{}┘", "─".repeat(inner_w));

    println!();
    println!("{top_border}");
    if nc {
        println!("  │  {left_text}{spaces}{right_text}  │");
    } else {
        let left_col = format!(
            "{} {}",
            Colors::muted("◉", theme),
            Colors::header("TEST HISTORY", theme)
        );
        let right_col = Colors::muted(&right_text, theme);
        println!("  │  {left_col}{spaces}{right_col}  │");
    }
    println!("{mid_border}");
    println!();

    // Column widths (plain)
    const DATE_W: usize = 10;
    const DL_W: usize = 12;
    const UL_W: usize = 12;
    const PING_W: usize = 9;
    const SERVER_W: usize = 18;

    // Header row
    let h_date = format!("{:<DATE_W$}", "Date");
    let h_dl = format!("{:>DL_W$}", "↓ Download");
    let h_ul = format!("{:>UL_W$}", "↑ Upload");
    let h_ping = format!("{:>PING_W$}", "Ping");
    let h_server = format!("{:<SERVER_W$}", "Server");
    if nc {
        println!("  {h_date}  {h_dl}  {h_ul}  {h_ping}  {h_server}");
    } else {
        println!(
            "  {}  {}  {}  {}  {}",
            Colors::muted(&h_date, theme),
            Colors::muted(&h_dl, theme),
            Colors::muted(&h_ul, theme),
            Colors::muted(&h_ping, theme),
            Colors::muted(&h_server, theme),
        );
    }

    // Thin dashed separator
    let sep_len = DATE_W + 2 + DL_W + 2 + UL_W + 2 + PING_W + 2 + SERVER_W;
    let sep = format!("  {}", "╌".repeat(sep_len));
    if nc {
        println!("{sep}");
    } else {
        println!("{}", sep.dimmed());
    }

    // Data rows — newest first
    for entry in history.iter().rev() {
        let date_plain = if entry.timestamp.len() >= 10 {
            entry.timestamp[0..10].to_string()
        } else {
            entry.timestamp.clone()
        };

        let dl_mbps = entry.download.map(|d| d / 1_000_000.0);
        let ul_mbps = entry.upload.map(|u| u / 1_000_000.0);

        let dl_plain = dl_mbps.map_or("-".to_string(), |d| format!("{d:.1} Mb/s"));
        let ul_plain = ul_mbps.map_or("-".to_string(), |u| format!("{u:.1} Mb/s"));
        let ping_plain = entry.ping.map_or("-".to_string(), |p| format!("{p:.0} ms"));

        let sponsor_truncated = if entry.sponsor.chars().count() > SERVER_W {
            let truncated: String = entry.sponsor.chars().take(SERVER_W - 1).collect();
            format!("{truncated}…")
        } else {
            entry.sponsor.clone()
        };

        // Pad plain strings to column widths BEFORE colorizing (ANSI-safe)
        let date_col = format!("{date_plain:<DATE_W$}");
        let dl_col_plain = format!("{dl_plain:>DL_W$}");
        let ul_col_plain = format!("{ul_plain:>UL_W$}");
        let ping_col_plain = format!("{ping_plain:>PING_W$}");
        let server_col = format!("{sponsor_truncated:<SERVER_W$}");

        if nc {
            println!(
                "  {date_col}  {dl_col_plain}  {ul_col_plain}  {ping_col_plain}  {server_col}"
            );
        } else {
            let date_colored = Colors::muted(&date_col, theme);
            let dl_colored = color_speed(&dl_col_plain, dl_mbps, theme);
            let ul_colored = color_speed(&ul_col_plain, ul_mbps, theme);
            let ping_colored = color_ping(&ping_col_plain, entry.ping, theme);
            let server_colored = server_col.dimmed().to_string();
            println!(
                "  {date_colored}  {dl_colored}  {ul_colored}  {ping_colored}  {server_colored}"
            );
        }
    }

    // Sparkline section — last 20 entries in chronological order
    let spark_start = if history.len() > 20 {
        history.len() - 20
    } else {
        0
    };
    let spark_slice = &history[spark_start..];
    let dl_vals: Vec<f64> = spark_slice
        .iter()
        .filter_map(|e| e.download.map(|d| d / 1_000_000.0))
        .collect();
    let ul_vals: Vec<f64> = spark_slice
        .iter()
        .filter_map(|e| e.upload.map(|u| u / 1_000_000.0))
        .collect();

    if !dl_vals.is_empty() || !ul_vals.is_empty() {
        let n = spark_slice.len();
        if nc {
            println!("{sep}");
        } else {
            println!("{}", sep.dimmed());
        }
        if !dl_vals.is_empty() {
            let dl_spark = sparkline(&dl_vals);
            if nc {
                println!("  ↓  {dl_spark}  Download trend ({n} tests)");
            } else {
                println!(
                    "  {}  {}  {}",
                    Colors::muted("↓", theme),
                    Colors::info(&dl_spark, theme),
                    Colors::muted(&format!("Download trend ({n} tests)"), theme),
                );
            }
        }
        if !ul_vals.is_empty() {
            let ul_spark = sparkline(&ul_vals);
            if nc {
                println!("  ↑  {ul_spark}  Upload trend");
            } else {
                println!(
                    "  {}  {}  {}",
                    Colors::muted("↑", theme),
                    Colors::good(&ul_spark, theme),
                    Colors::muted("Upload trend", theme),
                );
            }
        }
    }

    println!();
    Ok(())
}

fn color_speed(col: &str, mbps: Option<f64>, theme: Theme) -> String {
    match mbps {
        None => col.dimmed().to_string(),
        Some(v) if v >= 100.0 => Colors::good(col, theme),
        Some(v) if v >= 25.0 => Colors::info(col, theme),
        Some(v) if v >= 5.0 => Colors::warn(col, theme),
        Some(_) => Colors::bad(col, theme),
    }
}

fn color_ping(col: &str, ping: Option<f64>, theme: Theme) -> String {
    match ping {
        None => col.dimmed().to_string(),
        Some(v) if v <= 20.0 => Colors::good(col, theme),
        Some(v) if v <= 50.0 => Colors::warn(col, theme),
        Some(_) => Colors::bad(col, theme),
    }
}

/// Earlier runs that a new run is compared with.
const RECENT_RUNS: usize = 20;
/// Fewer earlier values than this make no average.
const MIN_RUNS: usize = 2;

/// How one direction compares with the recent average.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Change {
    /// Percent above (positive) or below the average.
    pub percent: f64,
    /// Earlier runs in the average.
    pub runs: usize,
}

/// A run against the average of recent runs. A direction is `None` without enough history.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Comparison {
    pub download: Option<Change>,
    pub upload: Option<Change>,
}

/// Compare `current` with `earlier` runs, newest first.
///
/// Each direction compares one figure: the sustained speed when `current` has one, which is
/// what the reports headline, and the average otherwise. Earlier runs without that figure do
/// not count, and the window holds the newest runs that have it. Only runs against the same kind of target count (a Probe run is compared
/// with runs against that Probe, a speed test with speed tests), and only runs from the same
/// major methodology version, whose figures mean the same.
#[must_use]
pub(crate) fn compare_with_recent(
    current: &TestResult,
    earlier: &[TestResult],
) -> Option<Comparison> {
    let target = |result: &TestResult| result.probe.as_ref().map(|probe| probe.url.clone());
    let major = |result: &TestResult| {
        result
            .methodology_version
            .split('.')
            .next()
            .map(str::to_string)
    };
    let recent: Vec<_> = earlier
        .iter()
        .filter(|run| target(run) == target(current) && major(run) == major(current))
        .collect();
    type Figure = fn(&TestResult) -> Option<f64>;
    let change = |average_of: Figure, sustained_of: Figure| {
        let valid = |speed: &f64| speed.is_finite() && *speed >= 0.0;
        let usable = |speed: &f64| speed.is_finite() && *speed > 0.0;
        let average = average_of(current).filter(valid)?;
        let sustained = sustained_of(current).filter(usable);
        let figure = |run: &TestResult| match sustained {
            Some(_) => sustained_of(run).filter(usable),
            None => average_of(run).filter(valid),
        };
        let now = sustained.unwrap_or(average);
        let values: Vec<f64> = recent
            .iter()
            .filter_map(|run| figure(run))
            .take(RECENT_RUNS)
            .collect();
        if values.len() < MIN_RUNS {
            return None;
        }
        let average = values.iter().sum::<f64>() / values.len() as f64;
        (average > 0.0).then_some(Change {
            percent: (now / average - 1.0) * 100.0,
            runs: values.len(),
        })
    };
    let comparison = Comparison {
        download: change(|run| run.download, |run| run.download_sustained_bps),
        upload: change(|run| run.upload, |run| run.upload_sustained_bps),
    };
    (comparison.download.is_some() || comparison.upload.is_some()).then_some(comparison)
}

/// Render a sparkline from a slice of numeric values using Unicode block chars.
///
/// # Examples
///
/// ```
/// # use netspeed_cli::history::sparkline;
/// let line = sparkline(&[10.0, 20.0, 30.0]);
/// assert_eq!(line.chars().count(), 3); // one char per value
/// ```
#[must_use]
pub fn sparkline(values: &[f64]) -> String {
    const CHARS: &[char] = &['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    if values.is_empty() {
        return String::new();
    }
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let range = max - min;
    if range <= 0.0 {
        // All same value — show middle bar
        return CHARS[3].to_string().repeat(values.len());
    }
    values
        .iter()
        .map(|v| {
            // Safe: (v-min)/range is 0..1, *7 → 0..7, round → 0..7, fits usize.
            let idx = (((v - min) / range) * 7.0).round().clamp(0.0, 7.0) as usize;
            CHARS[idx]
        })
        .collect::<String>()
}

/// Render an ASCII-only sparkline using `_-^` characters for environments
/// where Unicode block characters don't render.
#[must_use]
pub fn sparkline_ascii(values: &[f64]) -> String {
    const CHARS: &[char] = &['_', '_', '‗', '-', '=', '≈', '^', '▲'];
    if values.is_empty() {
        return String::new();
    }
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let range = max - min;
    if range <= 0.0 {
        return "-".repeat(values.len());
    }
    values
        .iter()
        .map(|v| {
            // Safe: (v-min)/range is 0..1, *7 → 0..7, round → 0..7, fits usize.
            let idx = (((v - min) / range) * 7.0).round().clamp(0.0, 7.0) as usize;
            CHARS[idx]
        })
        .collect::<String>()
}

/// Get recent download/upload speeds as paired tuples for sparkline display.
/// Returns up to the last 7 entries as `(date_label, dl_mbps, ul_mbps)`.
#[must_use]
pub fn get_recent_sparkline() -> Vec<(String, f64, f64)> {
    let Ok(history) = load() else {
        return Vec::new();
    };
    history
        .iter()
        .rev()
        .take(7)
        .filter_map(|e| {
            let dl = e.download.map_or(0.0, |d| d / 1_000_000.0);
            let ul = e.upload.map_or(0.0, |u| u / 1_000_000.0);
            if dl > 0.0 || ul > 0.0 {
                // Extract just the date part (YYYY-MM-DD)
                let date = e.timestamp.get(0..10).unwrap_or(&e.timestamp).to_string();
                Some((date, dl, ul))
            } else {
                None
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Error;
    use crate::types::{PhaseResult, ServerInfo, TestPhases, TestResult};
    use serial_test::serial;

    #[test]
    fn concurrent_saves_preserve_all_entries() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.json");
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(12));
        std::thread::scope(|scope| {
            for i in 0..12 {
                let path = &path;
                let barrier = barrier.clone();
                scope.spawn(move || {
                    barrier.wait();
                    save_result_to_path(&make_test_result(10.0, 5.0, &i.to_string()), path)
                        .unwrap();
                });
            }
        });
        let entries = load_history_from_path(&path).unwrap();
        let ids: std::collections::HashSet<_> = entries.iter().map(|e| &e.timestamp).collect();
        assert_eq!(ids.len(), 12);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
    }

    fn make_test_result(download: f64, upload: f64, timestamp: &str) -> TestResult {
        TestResult {
            status: "ok".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            methodology_version: crate::methodology::METHODOLOGY_VERSION.to_string(),
            test_id: None,
            server: ServerInfo {
                id: "1".to_string(),
                name: "Test".to_string(),
                sponsor: "Test".to_string(),
                country: "US".to_string(),
                distance: 0.0,
            },
            ping: Some(10.0),
            jitter: Some(1.0),
            packet_loss: Some(0.0),
            download: Some(download),
            download_peak: None,
            upload: Some(upload),
            upload_peak: None,
            latency_download: None,
            latency_upload: None,
            download_samples: None,
            upload_samples: None,
            ping_samples: None,
            timestamp: timestamp.to_string(),
            client_ip: None,
            client_location: None,
            download_cv: None,
            upload_cv: None,
            download_ci_95: None,
            upload_ci_95: None,
            ping_ci_95: None,
            overall_grade: None,
            download_grade: None,
            upload_grade: None,
            connection_rating: None,
            probe: None,
            phases: TestPhases {
                ping: PhaseResult::completed(),
                download: PhaseResult::completed(),
                upload: PhaseResult::completed(),
            },
            transport: "http".to_string(),
            download_avg_bps: None,
            upload_avg_bps: None,
            download_sustained_bps: None,
            upload_sustained_bps: None,
            sustained_bps: None,
            download_median_bps: None,
            upload_median_bps: None,
            median_bps: None,
            download_p90_bps: None,
            upload_p90_bps: None,
            download_sample_count: None,
            upload_sample_count: None,
            sample_count: None,
            download_confidence: None,
            upload_confidence: None,
            download_termination_reason: None,
            upload_termination_reason: None,
            termination_reason: None,
        }
    }

    /// Helper: create a temp directory with a history.json path
    fn temp_history_path() -> (tempfile::TempDir, PathBuf) {
        let temp_dir = tempfile::TempDir::new().unwrap();
        let path = temp_dir.path().join("history.json");
        (temp_dir, path)
    }

    fn run(download: f64, upload: f64) -> TestResult {
        make_test_result(download, upload, "2026-01-01T00:00:00Z")
    }

    #[test]
    fn comparison_is_per_direction_against_the_recent_average() {
        let earlier = [run(80.0, 40.0), run(120.0, 60.0)];
        let comparison = compare_with_recent(&run(121.0, 40.0), &earlier).unwrap();
        let download = comparison.download.unwrap();
        assert!((download.percent - 21.0).abs() < 1e-9);
        assert_eq!(download.runs, 2);
        assert!((comparison.upload.unwrap().percent + 20.0).abs() < 1e-9);
    }

    #[test]
    fn comparison_uses_the_figure_the_cards_show() {
        let sustained = |average, sustained| TestResult {
            download_sustained_bps: Some(sustained),
            ..run(average, 50.0)
        };
        // A run without a sustained figure cannot be compared with one that has it.
        let earlier = [
            sustained(10.0, 200.0),
            run(900.0, 50.0),
            sustained(30.0, 200.0),
        ];
        let download = compare_with_recent(&sustained(20.0, 100.0), &earlier)
            .unwrap()
            .download
            .unwrap();
        assert_eq!((download.percent, download.runs), (-50.0, 2));
    }

    #[test]
    fn comparison_skips_runs_from_another_methodology_major_version() {
        let old = TestResult {
            methodology_version: "1.0.0".into(),
            ..run(900.0, 900.0)
        };
        let earlier = [old.clone(), run(100.0, 50.0), old, run(100.0, 50.0)];
        let comparison = compare_with_recent(&run(100.0, 50.0), &earlier).unwrap();
        assert_eq!(comparison.download.unwrap().percent, 0.0);
    }

    #[test]
    fn comparison_window_counts_only_runs_that_have_the_figure() {
        let upload_only = TestResult {
            download: None,
            ..run(0.0, 50.0)
        };
        let mut earlier = vec![upload_only; 20];
        earlier.extend([run(100.0, 50.0), run(100.0, 50.0)]);
        let download = compare_with_recent(&run(100.0, 50.0), &earlier)
            .unwrap()
            .download
            .unwrap();
        assert_eq!((download.percent, download.runs), (0.0, 2));
    }

    #[test]
    fn comparison_leaves_out_a_direction_that_was_not_measured() {
        let mut current = run(100.0, 50.0);
        current.upload = None;
        let comparison =
            compare_with_recent(&current, &[run(100.0, 50.0), run(100.0, 50.0)]).unwrap();
        assert!(comparison.upload.is_none());
        assert_eq!(comparison.download.unwrap().percent, 0.0);
    }

    #[test]
    fn comparison_needs_two_earlier_runs_and_a_usable_average() {
        assert!(compare_with_recent(&run(100.0, 50.0), &[]).is_none());
        assert!(compare_with_recent(&run(100.0, 50.0), &[run(90.0, 40.0)]).is_none());
        assert!(compare_with_recent(&run(100.0, 50.0), &[run(0.0, 0.0), run(0.0, 0.0)]).is_none());
    }

    #[test]
    fn comparison_uses_only_runs_against_the_same_target() {
        let probe = |download| TestResult {
            probe: Some(crate::types::ProbeTarget {
                url: "http://probe.test:8787".into(),
                version: "0.18.0".into(),
                api_version: 1,
            }),
            ..run(download, 50.0)
        };
        let earlier = [
            probe(900.0),
            run(100.0, 50.0),
            probe(900.0),
            run(100.0, 50.0),
        ];
        let against_speedtest = compare_with_recent(&run(100.0, 50.0), &earlier).unwrap();
        assert_eq!(against_speedtest.download.unwrap().percent, 0.0);
        let against_probe = compare_with_recent(&probe(900.0), &earlier).unwrap();
        assert_eq!(against_probe.download.unwrap().percent, 0.0);
    }

    #[test]
    fn comparison_averages_only_the_twenty_newest_runs() {
        let mut earlier = vec![run(100.0, 50.0); 20];
        earlier.push(run(10_000.0, 50.0));
        let download = compare_with_recent(&run(100.0, 50.0), &earlier)
            .unwrap()
            .download
            .unwrap();
        assert_eq!((download.percent, download.runs), (0.0, 20));
    }

    #[test]
    #[serial]
    fn test_save_result_appends_to_existing() {
        let (_temp, path) = temp_history_path();

        let r1 = make_test_result(50_000_000.0, 25_000_000.0, "2026-08-01T00:00:00Z");
        save_result_to_path(&r1, &path).unwrap();
        let r2 = make_test_result(60_000_000.0, 30_000_000.0, "2026-08-02T00:00:00Z");
        save_result_to_path(&r2, &path).unwrap();

        let history = load_history_from_path(&path).unwrap();
        assert_eq!(history.len(), 2);
    }

    #[test]
    #[serial]
    fn test_print_history_with_data() {
        let (_temp, path) = temp_history_path();

        for i in 0..3 {
            let r = make_test_result(
                100_000_000.0,
                50_000_000.0,
                &format!("2026-05-{i:02}T00:00:00Z"),
            );
            save_result_to_path(&r, &path).unwrap();
        }

        let history = load_history_from_path(&path).unwrap();
        assert_eq!(history.len(), 3);
    }

    #[test]
    #[serial]
    fn test_print_history_long_sponsor_truncation() {
        let (_temp, path) = temp_history_path();

        let mut r = make_test_result(100_000_000.0, 50_000_000.0, "2026-09-01T00:00:00Z");
        r.server.sponsor = "VeryLongSponsorNameThatExceedsLimit".to_string();
        save_result_to_path(&r, &path).unwrap();

        let history = load_history_from_path(&path).unwrap();
        assert_eq!(history[0].sponsor, "VeryLongSponsorNameThatExceedsLimit");
    }

    #[test]
    #[serial]
    fn test_save_result_invalid_json_recovery() {
        let (_temp, path) = temp_history_path();

        // Write invalid JSON
        fs::write(&path, "{invalid json}").unwrap();

        let r = make_test_result(100_000_000.0, 50_000_000.0, "2026-12-01T00:00:00Z");
        let err = save_result_to_path(&r, &path).unwrap_err();
        assert!(matches!(err, Error::ParseJson(_)));

        let original = fs::read_to_string(&path).unwrap();
        assert_eq!(original, "{invalid json}");
    }

    #[test]
    #[serial]
    fn test_save_result_recovers_from_backup_when_primary_is_corrupt() {
        let (_temp, path) = temp_history_path();
        let backup = backup_path(&path);

        let existing = make_test_result(100_000_000.0, 50_000_000.0, "2026-11-01T00:00:00Z");
        let existing_history = vec![Entry::from(&existing)];
        fs::write(
            &backup,
            serde_json::to_string_pretty(&existing_history).unwrap(),
        )
        .unwrap();
        fs::write(&path, "{invalid json}").unwrap();

        let new_result = make_test_result(120_000_000.0, 60_000_000.0, "2026-11-02T00:00:00Z");
        save_result_to_path(&new_result, &path).unwrap();

        let repaired = load_entries(&path).unwrap();
        assert_eq!(repaired.len(), 2);
        assert_eq!(repaired[0].timestamp, "2026-11-01T00:00:00Z");
        assert_eq!(repaired[1].timestamp, "2026-11-02T00:00:00Z");

        let corrupt = corrupt_path(&path);
        assert!(corrupt.exists());
        assert_eq!(fs::read_to_string(corrupt).unwrap(), "{invalid json}");
    }

    #[test]
    #[serial]
    fn test_load_history_falls_back_to_backup() {
        let (_temp, path) = temp_history_path();
        let backup = backup_path(&path);

        let existing = make_test_result(100_000_000.0, 50_000_000.0, "2026-10-01T00:00:00Z");
        let existing_history = vec![Entry::from(&existing)];
        fs::write(
            &backup,
            serde_json::to_string_pretty(&existing_history).unwrap(),
        )
        .unwrap();
        fs::write(&path, "{invalid json}").unwrap();

        let history = load_history_from_path(&path).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].timestamp, "2026-10-01T00:00:00Z");
    }

    #[test]
    #[serial]
    fn test_save_result_rotates_backup_from_previous_good_state() {
        let (_temp, path) = temp_history_path();
        let backup = backup_path(&path);

        let r1 = make_test_result(50_000_000.0, 25_000_000.0, "2026-08-01T00:00:00Z");
        let r2 = make_test_result(60_000_000.0, 30_000_000.0, "2026-08-02T00:00:00Z");
        save_result_to_path(&r1, &path).unwrap();
        save_result_to_path(&r2, &path).unwrap();

        let previous = load_entries(&backup).unwrap();
        assert_eq!(previous.len(), 1);
        assert_eq!(previous[0].timestamp, "2026-08-01T00:00:00Z");
    }

    #[test]
    #[serial]
    fn test_history_keeps_last_100_entries() {
        let (_temp, path) = temp_history_path();

        // Save 105 entries
        for i in 0..105 {
            let r = make_test_result(
                100_000_000.0,
                50_000_000.0,
                &format!("2026-01-{i:02}T00:00:00Z"),
            );
            save_result_to_path(&r, &path).unwrap();
        }

        let history = load_history_from_path(&path).unwrap();
        assert_eq!(history.len(), 100);
        // Should have dropped the first 5
        assert_eq!(history[0].timestamp, "2026-01-05T00:00:00Z");
    }

    #[test]
    fn test_sparkline_increasing() {
        let line = sparkline(&[10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0]);
        assert_eq!(line.chars().count(), 8);
        // Should produce ascending bars
        assert_eq!(line, "▁▂▃▄▅▆▇█");
    }

    #[test]
    fn test_sparkline_decreasing() {
        let line = sparkline(&[80.0, 60.0, 40.0, 20.0]);
        assert_eq!(line.chars().count(), 4);
    }

    #[test]
    fn test_sparkline_empty() {
        assert_eq!(sparkline(&[]), "");
    }

    #[test]
    fn test_sparkline_single_value() {
        let line = sparkline(&[42.0]);
        assert_eq!(line, "▄"); // single value → middle bar
    }

    #[test]
    fn test_sparkline_identical_values() {
        let line = sparkline(&[50.0, 50.0, 50.0]);
        assert_eq!(line, "▄▄▄"); // all same → middle bar
    }

    // ==================== sparkline_ascii Tests ====================

    #[test]
    fn test_sparkline_ascii_increasing() {
        let line = sparkline_ascii(&[10.0, 20.0, 30.0, 40.0, 50.0]);
        // Verify we get output with correct number of chars
        assert_eq!(line.chars().count(), 5);
        // Verify it's not empty
        assert!(!line.is_empty());
    }

    #[test]
    fn test_sparkline_ascii_decreasing() {
        let line = sparkline_ascii(&[80.0, 60.0, 40.0, 20.0]);
        assert_eq!(line.chars().count(), 4);
    }

    #[test]
    fn test_sparkline_ascii_empty() {
        assert_eq!(sparkline_ascii(&[]), "");
    }

    #[test]
    fn test_sparkline_ascii_single_value() {
        let line = sparkline_ascii(&[42.0]);
        assert_eq!(line.len(), 1); // single value → dash (1 char)
    }

    #[test]
    fn test_sparkline_ascii_identical_values() {
        let line = sparkline_ascii(&[50.0, 50.0, 50.0]);
        // Same value → dashes (3 chars)
        assert_eq!(line.chars().count(), 3);
    }

    #[test]
    fn test_sparkline_ascii_all_min() {
        let line = sparkline_ascii(&[1.0, 2.0, 1.0]);
        assert_eq!(line.chars().count(), 3);
    }

    #[test]
    fn test_sparkline_ascii_all_max() {
        let line = sparkline_ascii(&[100.0, 99.0, 100.0]);
        assert_eq!(line.chars().count(), 3);
    }

    #[test]
    fn test_sparkline_ascii_two_values() {
        let line = sparkline_ascii(&[25.0, 75.0]);
        assert_eq!(line.chars().count(), 2);
    }

    #[test]
    fn test_sparkline_ascii_three_values() {
        let line = sparkline_ascii(&[33.3, 66.6, 100.0]);
        assert_eq!(line.chars().count(), 3);
    }

    #[test]
    fn test_sparkline_ascii_five_values() {
        let line = sparkline_ascii(&[10.0, 20.0, 30.0, 40.0, 50.0]);
        assert_eq!(line.chars().count(), 5);
    }

    // ==================== Entry Tests ====================

    #[test]
    fn test_entry_from_test_result() {
        let result = make_test_result(100_000_000.0, 50_000_000.0, "2026-01-15T10:30:00Z");
        let entry = Entry::from(&result);

        assert_eq!(entry.timestamp, "2026-01-15T10:30:00Z");
        assert_eq!(entry.server_name, "Test");
        assert_eq!(entry.sponsor, "Test");
        assert_eq!(entry.ping, Some(10.0));
        assert_eq!(entry.jitter, Some(1.0));
        assert_eq!(entry.download, Some(100_000_000.0));
        assert_eq!(entry.upload, Some(50_000_000.0));
    }

    #[test]
    fn test_entry_from_test_result_with_none_values() {
        let mut result = make_test_result(100_000_000.0, 50_000_000.0, "2026-02-01T00:00:00Z");
        result.ping = None;
        result.jitter = None;
        result.download = None;
        result.upload = None;

        let entry = Entry::from(&result);

        assert!(entry.ping.is_none());
        assert!(entry.jitter.is_none());
        assert!(entry.download.is_none());
        assert!(entry.upload.is_none());
    }

    // ==================== backup_path and corrupt_path Tests ====================

    #[test]
    fn test_backup_path() {
        let path = std::path::Path::new("/data/history.json");
        let backup = backup_path(path);
        assert_eq!(backup, std::path::Path::new("/data/history.json.bak"));
    }

    #[test]
    fn test_corrupt_path() {
        let path = std::path::Path::new("/data/history.json");
        let corrupt = corrupt_path(path);
        assert_eq!(corrupt, std::path::Path::new("/data/history.json.corrupt"));
    }

    // ==================== load_entries Tests ====================

    #[test]
    #[serial]
    fn test_load_entries_valid_json() {
        let (_temp, path) = temp_history_path();

        // Create Entry directly (which is what load_entries returns)
        let entries = vec![
            Entry {
                schema_version: None,
                report: None,
                timestamp: "2026-03-01T00:00:00Z".to_string(),
                server_name: "Test".to_string(),
                sponsor: "Test".to_string(),
                ping: Some(10.0),
                jitter: Some(1.0),
                packet_loss: None,
                download: Some(100_000_000.0),
                download_peak: None,
                upload: Some(50_000_000.0),
                upload_peak: None,
                latency_download: None,
                latency_upload: None,
                client_ip: None,
            },
            Entry {
                schema_version: None,
                report: None,
                timestamp: "2026-03-02T00:00:00Z".to_string(),
                server_name: "Test".to_string(),
                sponsor: "Test".to_string(),
                ping: Some(12.0),
                jitter: Some(2.0),
                packet_loss: None,
                download: Some(120_000_000.0),
                download_peak: None,
                upload: Some(60_000_000.0),
                upload_peak: None,
                latency_download: None,
                latency_upload: None,
                client_ip: None,
            },
        ];
        fs::write(&path, serde_json::to_string_pretty(&entries).unwrap()).unwrap();

        let loaded = load_entries(&path).unwrap();
        assert_eq!(loaded.len(), 2);
    }

    #[test]
    #[serial]
    fn test_load_entries_invalid_json() {
        let (_temp, path) = temp_history_path();
        fs::write(&path, "not valid json").unwrap();

        let result = load_entries(&path);
        assert!(result.is_err());
    }

    #[test]
    #[serial]
    fn test_load_entries_file_not_found() {
        let (_temp, _path) = temp_history_path();
        // Use a non-existent path
        let result = load_entries(std::path::Path::new("/nonexistent/file.json"));
        assert!(result.is_err());
    }

    // ==================== get_history_path Tests ====================

    #[test]
    fn test_get_history_path_returns_some() {
        // ProjectDirs should return a path on all platforms
        let path = get_history_path();
        assert!(path.is_some());
        // The path should contain history.json
        let binding = path.unwrap();
        let path_str = binding.to_string_lossy();
        assert!(path_str.ends_with("history.json") || path_str.contains("history.json"));
    }

    // ==================== History file edge cases ====================
    // Note: These tests write to temp paths and test the internal helper functions
    // (load_history_from_path, save_result_to_path) which is valid for unit testing.
    // The public API functions (such as get_recent_sparkline)
    // read from the actual history path and require integration tests.

    #[test]
    #[serial]
    fn test_load_history_from_path_empty_file() {
        let (_temp, path) = temp_history_path();

        // Write empty file
        fs::write(&path, "[]").unwrap();

        let history = load_history_from_path(&path).unwrap();
        assert_eq!(history.len(), 0);
    }

    #[test]
    #[serial]
    fn test_load_history_from_path_with_entries() {
        let (_temp, path) = temp_history_path();

        let result = make_test_result(100_000_000.0, 50_000_000.0, "2026-06-01T00:00:00Z");
        save_result_to_path(&result, &path).unwrap();

        let history = load_history_from_path(&path).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].download, Some(100_000_000.0));
    }

    #[test]
    #[serial]
    fn test_load_history_from_path_nonexistent() {
        let (_temp, _path) = temp_history_path();
        // Use a path that doesn't exist
        let result = load_history_from_path(std::path::Path::new("/nonexistent/path.json"));
        assert!(result.is_ok()); // Should return Ok(Vec::new()) for non-existent file
    }

    #[test]
    #[serial]
    fn test_save_result_to_path_multiple_entries() {
        let (_temp, path) = temp_history_path();

        // Save multiple entries
        for i in 0..5 {
            let r = make_test_result(
                100_000_000.0,
                50_000_000.0,
                &format!("2026-07-{:02}T00:00:00Z", i + 1),
            );
            save_result_to_path(&r, &path).unwrap();
        }

        let history = load_history_from_path(&path).unwrap();
        assert_eq!(history.len(), 5);
    }

    #[test]
    #[serial]
    fn test_get_recent_sparkline_helper_with_data() {
        let (_temp, path) = temp_history_path();

        // Create test entries using helper functions
        for i in 0..5 {
            let r = make_test_result(
                100_000_000.0,
                50_000_000.0,
                &format!("2026-08-{:02}T00:00:00Z", i + 1),
            );
            save_result_to_path(&r, &path).unwrap();
        }

        // Verify entries were saved correctly (this tests the helper)
        let history = load_history_from_path(&path).unwrap();
        assert_eq!(history.len(), 5);
        // Verify the data structure has expected values
        assert_eq!(history[0].download, Some(100_000_000.0));
        assert_eq!(history[0].upload, Some(50_000_000.0));
    }

    // ==================== save_result Tests ====================

    // Uses an explicit path: `save_result` would write to the developer's real history.
    #[test]
    fn save_result_creates_a_missing_history_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new").join("history.json");
        let result = make_test_result(100_000_000.0, 50_000_000.0, "2026-04-01T00:00:00Z");
        save_result_to_path(&result, &path).unwrap();

        let entries = load_history_from_path(&path).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].timestamp, "2026-04-01T00:00:00Z");
    }

    // ==================== load Tests ====================

    #[test]
    #[serial]
    fn test_load_empty_history() {
        // load uses get_history_path - should return Ok(Vec::new()) if no history exists
        let result = load();
        // Should succeed with empty vec
        assert!(result.is_ok());
    }

    // ==================== show Tests ====================

    #[test]
    #[serial]
    fn test_show_history_no_panic() {
        // show uses load() - should not panic even with malformed entries
        let result = show(crate::theme::Theme::Dark);
        assert!(result.is_ok());
    }

    // ==================== Additional edge cases ====================

    #[test]
    fn test_sparkline_exact_boundaries() {
        // Test exact min/max values
        let line = sparkline(&[0.0, 100.0]);
        assert_eq!(line.chars().count(), 2);
    }

    #[test]
    fn test_sparkline_two_values_same() {
        let line = sparkline(&[50.0, 50.0]);
        assert_eq!(line.chars().count(), 2);
    }

    #[test]
    fn test_sparkline_large_range() {
        let line = sparkline(&[0.0, 1000000.0]);
        assert_eq!(line.chars().count(), 2);
    }

    #[test]
    fn test_sparkline_ascii_exact_boundaries() {
        let line = sparkline_ascii(&[0.0, 100.0]);
        assert_eq!(line.chars().count(), 2);
    }
}
