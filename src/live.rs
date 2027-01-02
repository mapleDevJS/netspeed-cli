// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Scoped inline dashboard for a CLI run.
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Output {
    #[cfg(unix)]
    file: std::fs::File,
    #[cfg(not(unix))]
    term: console::Term,
}
impl Output {
    fn open() -> std::io::Result<Self> {
        #[cfg(unix)]
        {
            Self::open_terminal(libc::STDERR_FILENO)
        }
        #[cfg(not(unix))]
        {
            Ok(Self {
                term: console::Term::stderr(),
            })
        }
    }
    #[cfg(unix)]
    #[allow(unsafe_code)]
    fn open_terminal(descriptor: libc::c_int) -> std::io::Result<Self> {
        use std::os::unix::{ffi::OsStrExt, fs::OpenOptionsExt};
        let mut name = [0u8; 1024];
        // SAFETY: ttyname_r receives a valid writable buffer and stderr's descriptor.
        let error = unsafe { libc::ttyname_r(descriptor, name.as_mut_ptr().cast(), name.len()) };
        if error != 0 {
            return Err(std::io::Error::from_raw_os_error(error));
        }
        let end = name
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(name.len());
        let path = std::ffi::OsStr::from_bytes(&name[..end]);
        let file = std::fs::OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY)
            .open(path)?;
        Ok(Self { file })
    }
    fn write(&mut self, text: &str) -> std::io::Result<()> {
        #[cfg(unix)]
        {
            use std::io::Write;
            self.file.write_all(text.as_bytes())
        }
        #[cfg(not(unix))]
        {
            self.term.write_str(text)
        }
    }
    fn clear(&mut self, rows: usize) -> std::io::Result<()> {
        self.write(&"\x1b[1A\r\x1b[2K".repeat(rows))
    }
}

#[derive(Clone)]
pub(crate) struct Handle(Arc<Mutex<Model>>, Arc<AtomicU64>);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Initializing,
    DiscoveringServers,
    MeasuringLatency,
    TestingDownload,
    TestingUpload,
    Finalizing,
}
impl Phase {
    fn label(self) -> &'static str {
        match self {
            Self::Initializing => "Initializing",
            Self::DiscoveringServers => "Finding servers",
            Self::MeasuringLatency => "Testing latency",
            Self::TestingDownload => "Download",
            Self::TestingUpload => "Upload",
            Self::Finalizing => "Finalizing",
        }
    }
}
/// What a transfer's progress fraction is measured against.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ProgressBasis {
    /// A fixed wall-clock duration (`--duration`): fraction is phase-elapsed / total.
    Duration(f64),
    /// A byte cap (the default): fraction is bytes transferred / cap.
    Bytes,
    /// No fixed target (`--unlimited-bytes`): no fraction can be shown without misleading.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RunState {
    Running,
    Completed,
    Failed,
    Interrupted,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum LatencyState {
    Pending,
    Running,
    Completed {
        ping_ms: f64,
        jitter_ms: Option<f64>,
    },
    Skipped,
    Failed,
    Interrupted,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum TransferState {
    Pending,
    Running,
    Completed(f64),
    Skipped,
    Failed,
    Interrupted,
    Unavailable,
}
impl TransferState {
    fn text(self, bytes: bool) -> String {
        match self {
            Self::Pending => "waiting".into(),
            Self::Running => "measuring".into(),
            Self::Completed(rate) => {
                crate::formatter::ratings::format_speed_plain(rate * 1_000_000.0, bytes)
            }
            Self::Skipped => "skipped".into(),
            Self::Failed => "failed".into(),
            Self::Interrupted => "interrupted".into(),
            Self::Unavailable => "unavailable".into(),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layout {
    Minimal,
    Compact,
    Standard,
    Expanded,
}
impl Layout {
    fn for_size(width: u16, height: u16) -> Self {
        if width < 50 || height < 5 {
            Self::Minimal
        } else if width < 75 || height < 7 {
            Self::Compact
        } else if width < 110 || height < 9 {
            Self::Standard
        } else {
            Self::Expanded
        }
    }
    fn chart_width(self) -> usize {
        match self {
            Self::Minimal => 0,
            Self::Compact => 16,
            Self::Standard => 32,
            Self::Expanded => 48,
        }
    }
}

#[derive(Clone)]
struct Model {
    phase: Phase,
    state: RunState,
    latency: LatencyState,
    download: TransferState,
    upload: TransferState,
    rate: Option<f64>,
    samples: VecDeque<(u64, Instant, f64)>,
    bytes: u64,
    progress: f64,
    progress_basis: ProgressBasis,
    context: String,
    warnings: Vec<String>,
    omitted_warnings: usize,
}
impl Handle {
    pub(crate) fn new() -> Self {
        Handle(
            Arc::new(Mutex::new(Model {
                phase: Phase::Initializing,
                state: RunState::Running,
                latency: LatencyState::Pending,
                download: TransferState::Pending,
                upload: TransferState::Pending,
                rate: None,
                samples: VecDeque::with_capacity(48),
                bytes: 0,
                progress: 0.0,
                progress_basis: ProgressBasis::Unknown,
                context: String::new(),
                warnings: Vec::new(),
                omitted_warnings: 0,
            })),
            Arc::new(AtomicU64::new(0)),
        )
    }

    pub(crate) fn phase(&self, phase: Phase) {
        let mut model = self.0.lock().unwrap_or_else(|e| e.into_inner());
        model.phase = phase;
        match phase {
            Phase::MeasuringLatency => model.latency = LatencyState::Running,
            Phase::TestingDownload => model.download = TransferState::Running,
            Phase::TestingUpload => model.upload = TransferState::Running,
            _ => {}
        }
        model.rate = None;
        model.bytes = 0;
        model.progress = 0.0;
        model.progress_basis = ProgressBasis::Unknown;
        model.samples.clear();
    }
    pub(crate) fn set_transfer_target(&self, basis: ProgressBasis) {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .progress_basis = basis;
    }
    pub(crate) fn latency_measured(&self, ping_ms: f64, jitter_ms: Option<f64>) {
        let mut model = self.0.lock().unwrap_or_else(|e| e.into_inner());
        model.latency = LatencyState::Completed { ping_ms, jitter_ms };
    }
    pub(crate) fn latency_skipped(&self) {
        let mut model = self.0.lock().unwrap_or_else(|e| e.into_inner());
        model.latency = LatencyState::Skipped;
    }
    pub(crate) fn transfer_finished(&self, upload: bool, rate: Option<f64>) {
        let mut model = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let state = match rate {
            None => TransferState::Skipped,
            Some(rate) if rate.is_finite() && rate >= 0.0 => TransferState::Completed(rate),
            Some(_) => TransferState::Unavailable,
        };
        if upload {
            model.upload = state;
        } else {
            model.download = state;
        }
    }
    pub(crate) fn finish(&self, state: RunState) {
        let mut model = self.0.lock().unwrap_or_else(|e| e.into_inner());
        model.state = state;
        let (interrupted, latency_interrupted) = match state {
            RunState::Failed => (TransferState::Failed, LatencyState::Failed),
            RunState::Interrupted => (TransferState::Interrupted, LatencyState::Interrupted),
            _ => return,
        };
        if model.latency == LatencyState::Running {
            model.latency = latency_interrupted;
        }
        if model.download == TransferState::Running {
            model.download = interrupted;
        }
        if model.upload == TransferState::Running {
            model.upload = interrupted;
        }
    }
    pub(crate) fn context(&self, text: String) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).context =
            crate::terminal::sanitize_display_text(&text, 120);
    }
    pub(crate) fn warning(&self, text: &str) {
        let mut model = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if model.warnings.len() < 32 {
            model.warnings.push(crate::terminal::sanitize_warning(text));
        } else {
            model.omitted_warnings += 1;
        }
    }
    pub(crate) fn sample(&self, rate: f64, bytes: u64, progress: f64) {
        let sequence = self.1.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut model) = self.0.try_lock() {
            model.rate = Some(rate);
            model.bytes = bytes;
            model.progress = progress.clamp(0.0, 1.0);
            if model.samples.len() == 48 {
                model.samples.pop_front();
            }
            model.samples.push_back((sequence, Instant::now(), rate));
        }
    }
}
pub(crate) struct Session {
    handle: Handle,
    stop: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
}
/// Where a phase's live progress goes: a one-shot run's own worker-thread renderer, or a
/// [`Handle`] supplied by an external caller (the interactive session, #325) that renders the
/// same [`Handle`] state itself instead of letting [`Session`] write straight to the TTY.
pub(crate) enum LiveSink {
    Owned(Session),
    External(Handle),
}

impl LiveSink {
    pub(crate) fn handle(&self) -> Handle {
        match self {
            Self::Owned(session) => session.handle(),
            Self::External(handle) => handle.clone(),
        }
    }
}

/// A frame of the shared live-progress rendering, for a caller that keeps its own [`Handle`]
/// instead of a [`Session`] (the interactive session, #325).
pub(crate) fn render_frame(
    handle: &Handle,
    width: u16,
    height: u16,
    elapsed: Duration,
    phase_elapsed: Duration,
    bytes: bool,
) -> Vec<String> {
    let snapshot = handle.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
    render(&snapshot, width, height, elapsed, phase_elapsed, bytes)
}

/// The run's current phase, for a caller driving its own redraw loop from a [`Handle`].
pub(crate) fn current_phase(handle: &Handle) -> Phase {
    handle.0.lock().unwrap_or_else(|e| e.into_inner()).phase
}

impl Session {
    pub(crate) fn start(bytes: bool, theme: crate::theme::Theme) -> Option<Self> {
        let mut output = Output::open().ok()?;
        let handle = Handle::new();
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let model = handle.clone();
        let worker = std::thread::Builder::new()
            .name("netspeed-live".into())
            .spawn(move || {
                let term = console::Term::stderr();
                let start = Instant::now();
                let mut phase_start = start;
                let mut last_phase = None;
                let mut rows = 0;
                'frames: while !worker_stop.load(Ordering::Acquire) {
                    let (height, width) = term.size();
                    let snapshot = model.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    if last_phase != Some(snapshot.phase) {
                        phase_start = Instant::now();
                        last_phase = Some(snapshot.phase);
                    }
                    let lines = render(
                        &snapshot,
                        width,
                        height,
                        start.elapsed(),
                        phase_start.elapsed(),
                        bytes,
                    );
                    if output.clear(rows).is_err() {
                        model.warning("Live display unavailable. Testing continues with a static final report.");
                        break;
                    }
                    rows = 0;
                    for (index, line) in lines.into_iter().enumerate() {
                        let line =
                            console::truncate_str(&line, (width as usize).saturating_sub(1), "");
                        let line = if crate::terminal::no_color()
                            || theme == crate::theme::Theme::Monochrome
                        {
                            line.into_owned()
                        } else if index == 1 {
                            if matches!(snapshot.phase, Phase::TestingUpload) {
                                crate::theme::Colors::header(&line, theme)
                            } else {
                                crate::theme::Colors::info(&line, theme)
                            }
                        } else {
                            crate::theme::Colors::muted(&line, theme)
                        };
                        if output.write(&format!("{line}\n")).is_err() {
                            model.warning("Live display unavailable. Testing continues with a static final report.");
                            break 'frames;
                        }
                        rows += 1;
                    }
                    std::thread::park_timeout(Duration::from_millis(100));
                }
                let _ = output.clear(rows);
            })
            .ok()?;
        Some(Self {
            handle,
            stop,
            worker: Some(worker),
        })
    }
    pub(crate) fn handle(&self) -> Handle {
        self.handle.clone()
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        let running = self
            .handle
            .0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .state
            == RunState::Running;
        if running {
            self.handle.finish(RunState::Interrupted);
        }
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            worker.thread().unpark();
            let _ = worker.join();
        }
        let model = self.handle.0.lock().unwrap_or_else(|e| e.into_inner());
        for warning in &model.warnings {
            eprintln!("{warning}");
        }
        if model.omitted_warnings > 0 {
            eprintln!("{} additional warnings", model.omitted_warnings);
        }
    }
}

/// The three in-progress cards (Latency, Download, Upload). Never graded: a
/// grade is only meaningful once the final report computes one.
fn build_cards(model: &Model, bytes: bool) -> [crate::formatter::card_view::Card; 3] {
    use crate::formatter::card_view::{Card, Direction};
    let latency_body = match model.latency {
        LatencyState::Pending => vec!["waiting".to_string()],
        LatencyState::Running => vec!["measuring".to_string()],
        LatencyState::Completed { ping_ms, jitter_ms } => {
            let mut body = vec![format!("{ping_ms:.1} ms")];
            if let Some(jitter_ms) = jitter_ms {
                body.push(format!("jitter {jitter_ms:.1} ms"));
            }
            body
        }
        LatencyState::Skipped => vec!["skipped".to_string()],
        LatencyState::Failed => vec!["failed".to_string()],
        LatencyState::Interrupted => vec!["interrupted".to_string()],
    };
    let transfer_body = |state: TransferState, phase: Phase| -> Vec<String> {
        if model.phase == phase && state == TransferState::Running {
            match model.rate {
                Some(rate) if rate.is_finite() && rate >= 0.0 => vec![
                    crate::formatter::ratings::format_speed_plain(rate * 1_000_000.0, bytes),
                    "measuring".to_string(),
                ],
                _ => vec!["measuring".to_string()],
            }
        } else {
            vec![state.text(bytes)]
        }
    };
    [
        Card {
            title: "Latency",
            direction: None,
            grade: None,
            body: latency_body,
        },
        Card {
            title: Direction::Download.label(),
            direction: Some(Direction::Download),
            grade: None,
            body: transfer_body(model.download, Phase::TestingDownload),
        },
        Card {
            title: Direction::Upload.label(),
            direction: Some(Direction::Upload),
            grade: None,
            body: transfer_body(model.upload, Phase::TestingUpload),
        },
    ]
}

/// The progress fraction for the currently active transfer, or `None` when no
/// total is known (an `--unlimited-bytes` run): a bar or "of Ns" there would
/// misrepresent a test that has no target to reach.
fn transfer_fraction(model: &Model, phase_elapsed: Duration) -> Option<f64> {
    if !matches!(model.phase, Phase::TestingDownload | Phase::TestingUpload) {
        return None;
    }
    match model.progress_basis {
        ProgressBasis::Duration(total) if total > 0.0 => {
            Some((phase_elapsed.as_secs_f64() / total).clamp(0.0, 1.0))
        }
        ProgressBasis::Duration(_) => None,
        ProgressBasis::Bytes => Some(model.progress.clamp(0.0, 1.0)),
        ProgressBasis::Unknown => None,
    }
}

fn render(
    model: &Model,
    width: u16,
    height: u16,
    elapsed: Duration,
    phase_elapsed: Duration,
    bytes: bool,
) -> Vec<String> {
    let layout = Layout::for_size(width, height);
    let w = (width as usize).saturating_sub(2);
    let label = match model.state {
        RunState::Running => model.phase.label(),
        RunState::Completed => "Completed",
        RunState::Failed => "Failed",
        RunState::Interrupted => "Interrupted",
    };
    let mut blocks: Vec<Vec<String>> =
        vec![vec![format!("  {}  {:.1}s", label, elapsed.as_secs_f64())]];

    {
        let cards = build_cards(model, bytes);
        let short = (height as usize) < 12 || matches!(layout, Layout::Compact | Layout::Minimal);
        let paint = crate::formatter::card_view::Paint {
            plain: true,
            theme: crate::theme::Theme::Dark,
        };
        let card_block: Vec<String> =
            crate::formatter::card_view::card_lines(&cards, w, short, paint)
                .into_iter()
                .map(|line| format!("  {line}"))
                .collect();
        if !card_block.is_empty() {
            blocks.push(card_block);
        }
    }

    if let Some(rate) = model.rate {
        let rate_text = if rate.is_finite() && rate >= 0.0 {
            crate::formatter::ratings::format_speed_plain(rate * 1_000_000.0, bytes)
        } else {
            "unavailable".into()
        };
        if layout == Layout::Minimal {
            blocks.push(vec![format!("  {rate_text}")]);
        } else {
            let max = model
                .samples
                .iter()
                .map(|(_, _, rate)| *rate)
                .filter(|v| v.is_finite())
                .fold(1.0, f64::max);
            let glyphs = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
            let mut previous = None;
            let mut chart = String::new();
            for (sequence, timestamp, value) in &model.samples {
                if previous.is_some_and(|(last, time)| {
                    *sequence > last + 1
                        || timestamp.saturating_duration_since(time) > Duration::from_millis(100)
                }) {
                    chart.push(' ');
                }
                chart.push(if value.is_finite() && *value >= 0.0 {
                    glyphs[((value / max).clamp(0.0, 1.0) * 7.0).round() as usize]
                } else {
                    ' '
                });
                previous = Some((*sequence, *timestamp));
            }
            let chart = chart
                .chars()
                .rev()
                .take(
                    (width as usize)
                        .saturating_sub(12)
                        .min(layout.chart_width()),
                )
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<String>();
            blocks.push(vec![format!("  {rate_text}"), format!("  {chart} samples")]);
        }
    }

    if layout != Layout::Minimal
        && matches!(model.phase, Phase::TestingDownload | Phase::TestingUpload)
    {
        let mut block = Vec::new();
        if let Some(fraction) = transfer_fraction(model, phase_elapsed) {
            let bar_width = (width as usize).saturating_sub(4).clamp(4, 60);
            let filled = ((bar_width as f64) * fraction).round() as usize;
            let filled = filled.min(bar_width);
            block.push(format!(
                "  {}{}",
                "━".repeat(filled),
                "─".repeat(bar_width - filled)
            ));
        }
        let transferred = crate::common::format_data_size(model.bytes);
        block.push(match model.progress_basis {
            ProgressBasis::Duration(total) if total > 0.0 => format!(
                "  {:.1}s of {total:.0}s   {transferred} transferred",
                phase_elapsed.as_secs_f64()
            ),
            _ => format!(
                "  {:.1}s   {transferred} transferred",
                phase_elapsed.as_secs_f64()
            ),
        });
        blocks.push(block);
    }

    if layout != Layout::Minimal && !model.context.is_empty() {
        blocks.push(vec![format!("  {}", model.context)]);
    }

    let budget = (height as usize).saturating_sub(1).max(1);
    let mut lines = Vec::new();
    for block in blocks {
        if lines.len() + block.len() > budget {
            continue;
        }
        lines.extend(block);
    }
    lines
        .into_iter()
        .map(|line| {
            console::truncate_str(&line, (width as usize).saturating_sub(1), "").into_owned()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout_modes_use_both_dimensions() {
        assert_eq!(Layout::for_size(40, 24), Layout::Minimal);
        assert_eq!(Layout::for_size(60, 24), Layout::Compact);
        assert_eq!(Layout::for_size(80, 24), Layout::Standard);
        assert_eq!(Layout::for_size(120, 24), Layout::Expanded);
        assert_eq!(Layout::for_size(120, 4), Layout::Minimal);
        assert_eq!(Layout::for_size(120, 6), Layout::Compact);
        assert_eq!(Layout::for_size(120, 8), Layout::Standard);
    }

    #[test]
    fn lifecycle_keeps_completed_data_and_distinguishes_skips_failure_and_interruption() {
        let handle = Handle::new();
        handle.phase(Phase::TestingDownload);
        handle.transfer_finished(false, Some(80.0));
        handle.phase(Phase::TestingUpload);
        handle.finish(RunState::Failed);
        {
            let model = handle.0.lock().unwrap();
            assert_eq!(model.download, TransferState::Completed(80.0));
            assert_eq!(model.upload, TransferState::Failed);
            assert_eq!(model.state, RunState::Failed);
        }
        let handle = Handle::new();
        handle.transfer_finished(false, None);
        handle.phase(Phase::TestingUpload);
        drop(Session {
            handle: handle.clone(),
            stop: Arc::new(AtomicBool::new(false)),
            worker: None,
        });
        let model = handle.0.lock().unwrap();
        assert_eq!(model.download, TransferState::Skipped);
        assert_eq!(model.upload, TransferState::Interrupted);
        assert_eq!(model.state, RunState::Interrupted);
    }

    #[test]
    fn transfer_state_text_distinguishes_all_six_required_states() {
        assert_eq!(TransferState::Pending.text(false), "waiting");
        assert_eq!(TransferState::Running.text(false), "measuring");
        assert_eq!(TransferState::Skipped.text(false), "skipped");
        assert_eq!(TransferState::Failed.text(false), "failed");
        assert_eq!(TransferState::Interrupted.text(false), "interrupted");
        assert!(TransferState::Completed(80.0).text(false).contains("80"));
    }

    #[test]
    fn latency_moves_from_waiting_to_measuring_to_completed_with_and_without_jitter() {
        let handle = Handle::new();
        assert_eq!(handle.0.lock().unwrap().latency, LatencyState::Pending);
        handle.phase(Phase::MeasuringLatency);
        assert_eq!(handle.0.lock().unwrap().latency, LatencyState::Running);
        handle.latency_measured(9.2, Some(1.4));
        assert_eq!(
            handle.0.lock().unwrap().latency,
            LatencyState::Completed {
                ping_ms: 9.2,
                jitter_ms: Some(1.4)
            }
        );
        let handle = Handle::new();
        handle.phase(Phase::MeasuringLatency);
        handle.latency_measured(9.2, None);
        assert_eq!(
            handle.0.lock().unwrap().latency,
            LatencyState::Completed {
                ping_ms: 9.2,
                jitter_ms: None
            }
        );
    }

    #[test]
    fn latency_skip_failure_and_interruption_are_distinct() {
        let handle = Handle::new();
        handle.latency_skipped();
        assert_eq!(handle.0.lock().unwrap().latency, LatencyState::Skipped);

        let handle = Handle::new();
        handle.phase(Phase::MeasuringLatency);
        handle.finish(RunState::Failed);
        assert_eq!(handle.0.lock().unwrap().latency, LatencyState::Failed);

        let handle = Handle::new();
        handle.phase(Phase::MeasuringLatency);
        handle.finish(RunState::Interrupted);
        assert_eq!(handle.0.lock().unwrap().latency, LatencyState::Interrupted);
    }

    #[test]
    fn completed_zero_and_unavailable_transfer_are_distinct() {
        let handle = Handle::new();
        handle.transfer_finished(false, Some(0.0));
        handle.transfer_finished(true, Some(f64::NAN));
        handle.finish(RunState::Completed);
        let model = handle.0.lock().unwrap();
        assert_eq!(model.download, TransferState::Completed(0.0));
        assert_eq!(model.upload, TransferState::Unavailable);
        assert_eq!(model.state, RunState::Completed);
    }
    #[cfg(unix)]
    #[test]
    #[allow(unsafe_code)]
    fn full_terminal_buffer_returns_without_blocking_or_changing_stream_flags() {
        use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
        let mut master = -1;
        let mut slave = -1;
        // SAFETY: openpty receives valid pointers for its two output descriptors.
        assert_eq!(
            unsafe {
                libc::openpty(
                    &mut master,
                    &mut slave,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            },
            0
        );
        // SAFETY: successful openpty transfers ownership of both descriptors.
        let _master = unsafe { OwnedFd::from_raw_fd(master) };
        // SAFETY: successful openpty transfers ownership of the slave descriptor.
        let slave = unsafe { OwnedFd::from_raw_fd(slave) };
        // SAFETY: F_GETFL reads flags from an owned, valid descriptor.
        let original_flags = unsafe { libc::fcntl(slave.as_raw_fd(), libc::F_GETFL) };
        let mut output = Output::open_terminal(slave.as_raw_fd()).unwrap();
        let block = "x".repeat(4096);
        let start = Instant::now();
        let mut full = false;
        for _ in 0..1024 {
            if let Err(error) = output.write(&block) {
                assert_eq!(error.kind(), std::io::ErrorKind::WouldBlock);
                full = true;
                break;
            }
        }
        assert!(full, "expected the unread PTY buffer to fill");
        assert!(start.elapsed() < Duration::from_secs(2));
        // SAFETY: F_GETFL reads flags from the same owned descriptor.
        assert_eq!(
            unsafe { libc::fcntl(slave.as_raw_fd(), libc::F_GETFL) },
            original_flags
        );
    }
    fn fixture() -> Model {
        Model {
            phase: Phase::TestingDownload,
            state: RunState::Running,
            latency: LatencyState::Completed {
                ping_ms: 9.2,
                jitter_ms: Some(1.4),
            },
            download: TransferState::Running,
            upload: TransferState::Pending,
            rate: Some(80.0),
            samples: VecDeque::from([
                (1, Instant::now(), 80.0),
                (2, Instant::now(), 0.0),
                (4, Instant::now(), 40.0),
            ]),
            bytes: 1_000_000,
            progress: 0.4,
            progress_basis: ProgressBasis::Bytes,
            context: "東京 Test Server".into(),
            warnings: Vec::new(),
            omitted_warnings: 0,
        }
    }
    #[test]
    fn live_frames_fit_all_supported_sizes_and_byte_mode() {
        for width in [40, 60, 80, 120] {
            for height in [1, 4, 8, 24] {
                let frame = render(
                    &fixture(),
                    width,
                    height,
                    Duration::from_secs(1),
                    Duration::from_secs(1),
                    true,
                );
                assert!(frame.len() <= (height as usize).saturating_sub(1).max(1));
                assert!(
                    frame
                        .iter()
                        .all(|line| console::measure_text_width(line) < width as usize)
                );
                if height >= 4 {
                    assert!(frame.join("\n").contains("MB/s"));
                }
            }
        }
    }
    #[test]
    fn chart_keeps_zero_and_missing_sample_gap() {
        let frame = render(
            &fixture(),
            80,
            24,
            Duration::from_secs(1),
            Duration::from_secs(1),
            false,
        )
        .join("\n");
        assert!(frame.contains("█▁ ▅"));
    }
    #[test]
    fn transfer_target_is_reset_to_unknown_on_every_phase_change() {
        let handle = Handle::new();
        handle.set_transfer_target(ProgressBasis::Duration(10.0));
        assert_eq!(
            handle.0.lock().unwrap().progress_basis,
            ProgressBasis::Duration(10.0)
        );
        handle.phase(Phase::TestingUpload);
        assert_eq!(
            handle.0.lock().unwrap().progress_basis,
            ProgressBasis::Unknown
        );
    }

    #[test]
    fn sample_stores_a_clamped_progress_fraction() {
        let handle = Handle::new();
        handle.sample(80.0, 1_000, 0.5);
        assert!((handle.0.lock().unwrap().progress - 0.5).abs() < f64::EPSILON);
        handle.sample(80.0, 1_000, 1.4);
        assert!((handle.0.lock().unwrap().progress - 1.0).abs() < f64::EPSILON);
        handle.sample(80.0, 1_000, -0.4);
        assert!(handle.0.lock().unwrap().progress.abs() < f64::EPSILON);
    }

    #[test]
    fn display_publication_is_bounded_and_nonblocking() {
        let handle = Handle(Arc::new(Mutex::new(fixture())), Arc::new(AtomicU64::new(0)));
        {
            let _guard = handle.0.lock().unwrap();
            handle.sample(1.0, 1, 0.0);
        }
        for i in 0..1000 {
            handle.sample(i as f64, i, 0.0);
        }
        let samples = &handle.0.lock().unwrap().samples;
        assert_eq!(samples.len(), 48);
        assert_eq!(samples.front().unwrap().0, 953);
        assert_eq!(samples.back().unwrap().0, 1000);
    }

    #[test]
    fn render_never_emits_ansi_escapes() {
        let frame = render(
            &fixture(),
            120,
            24,
            Duration::from_secs(3),
            Duration::from_secs(2),
            false,
        );
        assert!(!frame.join("\n").contains('\u{1b}'));
    }

    #[test]
    fn cards_appear_boxed_with_matched_borders_when_space_allows() {
        let frame = render(
            &fixture(),
            120,
            24,
            Duration::from_secs(3),
            Duration::from_secs(2),
            false,
        )
        .join("\n");
        assert!(frame.contains("╭─ Latency"), "{frame}");
        assert!(frame.contains("╭─ ↓ Download"), "{frame}");
        assert!(frame.contains("╭─ ↑ Upload"), "{frame}");
        assert_eq!(
            frame.matches('╭').count(),
            frame.matches('╰').count(),
            "{frame}"
        );
    }

    #[test]
    fn no_line_is_a_broken_box_fragment_at_any_supported_size() {
        for width in [40, 60, 80, 120] {
            for height in [1, 4, 8, 9, 11, 12, 24] {
                let frame = render(
                    &fixture(),
                    width,
                    height,
                    Duration::from_secs(3),
                    Duration::from_secs(2),
                    false,
                )
                .join("\n");
                assert_eq!(
                    frame.matches('╭').count(),
                    frame.matches('╰').count(),
                    "{width}x{height}: {frame}"
                );
            }
        }
    }

    #[test]
    fn states_are_shown_as_text_even_at_minimal_width_when_height_allows() {
        let frame = render(
            &fixture(),
            40,
            24,
            Duration::from_secs(3),
            Duration::from_secs(2),
            false,
        )
        .join("\n");
        assert_eq!(Layout::for_size(40, 24), Layout::Minimal);
        assert!(
            frame.contains("waiting") || frame.contains("Upload"),
            "{frame}"
        );
    }

    #[test]
    fn bytes_reset_with_the_rest_of_the_transfer_state_on_a_phase_change() {
        let mut model = fixture();
        model.phase = Phase::TestingDownload;
        model.bytes = 500_000_000;
        let handle = Handle(Arc::new(Mutex::new(model)), Arc::new(AtomicU64::new(0)));
        handle.phase(Phase::TestingUpload);
        assert_eq!(handle.0.lock().unwrap().bytes, 0);
    }

    #[test]
    fn download_card_shows_each_required_state_as_distinguishable_text() {
        let narrow = |download: TransferState, phase: Phase| {
            let mut model = fixture();
            model.phase = phase;
            model.download = download;
            render(
                &model,
                60,
                6,
                Duration::from_secs(1),
                Duration::from_secs(1),
                false,
            )
            .join("\n")
        };
        assert!(narrow(TransferState::Pending, Phase::MeasuringLatency).contains("waiting"));
        assert!(narrow(TransferState::Running, Phase::TestingDownload).contains("measuring"));
        assert!(narrow(TransferState::Completed(80.0), Phase::TestingUpload).contains("80"));
        assert!(narrow(TransferState::Skipped, Phase::TestingUpload).contains("skipped"));
        assert!(narrow(TransferState::Failed, Phase::Finalizing).contains("failed"));
        assert!(narrow(TransferState::Interrupted, Phase::Finalizing).contains("interrupted"));
    }

    #[test]
    fn progress_bar_uses_phase_time_for_duration_basis_and_clamps_past_the_end() {
        let mut model = fixture();
        model.phase = Phase::TestingDownload;
        model.progress_basis = ProgressBasis::Duration(10.0);
        let mid = render(
            &model,
            120,
            24,
            Duration::from_secs(4),
            Duration::from_secs(4),
            false,
        )
        .join("\n");
        assert!(mid.contains("4.0s of 10s"), "{mid}");
        assert!(mid.contains('━'), "{mid}");
        let past = render(
            &model,
            120,
            24,
            Duration::from_secs(20),
            Duration::from_secs(20),
            false,
        )
        .join("\n");
        assert!(past.contains("20.0s of 10s"), "{past}");
        let bar_line = past
            .lines()
            .find(|l| l.trim().chars().all(|c| c == '━' || c == '─'))
            .unwrap();
        assert!(!bar_line.contains('─'), "{bar_line}");
    }

    #[test]
    fn progress_bar_uses_byte_fraction_for_bytes_basis() {
        let mut model = fixture();
        model.phase = Phase::TestingDownload;
        model.progress_basis = ProgressBasis::Bytes;
        model.progress = 0.5;
        let frame = render(
            &model,
            120,
            24,
            Duration::from_secs(4),
            Duration::from_secs(4),
            false,
        )
        .join("\n");
        assert!(!frame.contains("of "), "{frame}");
        assert!(frame.contains('━'), "{frame}");
    }

    #[test]
    fn progress_bar_is_omitted_when_the_total_is_unknown() {
        let mut model = fixture();
        model.phase = Phase::TestingDownload;
        model.progress_basis = ProgressBasis::Unknown;
        let frame = render(
            &model,
            120,
            24,
            Duration::from_secs(4),
            Duration::from_secs(4),
            false,
        )
        .join("\n");
        assert!(!frame.contains("of "), "{frame}");
        assert!(!frame.contains('━'), "{frame}");
    }

    #[test]
    #[ignore = "manual deterministic visual and performance evidence"]
    fn render_evidence() {
        let model_fixture = fixture();
        println!(
            "Minimal fixture\n{}",
            render(
                &model_fixture,
                80,
                4,
                Duration::from_secs(1),
                Duration::from_secs(1),
                false
            )
            .join("\n")
        );
        println!(
            "Diagnostic fixture\n{}",
            render(
                &model_fixture,
                80,
                24,
                Duration::from_secs(1),
                Duration::from_secs(1),
                false
            )
            .join("\n")
        );
        let start = Instant::now();
        for _ in 0..10_000 {
            std::hint::black_box(render(
                &model_fixture,
                80,
                24,
                Duration::from_secs(1),
                Duration::from_secs(1),
                false,
            ));
        }
        println!("10000 frame builds took {:?}", start.elapsed());
        let handle = Handle(
            Arc::new(Mutex::new(model_fixture)),
            Arc::new(AtomicU64::new(0)),
        );
        let start = Instant::now();
        for index in 0..100_000 {
            handle.sample(std::hint::black_box(100.0), index, 0.5);
        }
        let live_publication = start.elapsed();

        let hidden_tracker = crate::progress::Tracker::hidden("Download");
        let start = Instant::now();
        for index in 0..100_000 {
            hidden_tracker.publish(std::hint::black_box(100.0), 0.5, index);
        }
        let hidden_publication = start.elapsed();
        println!("100000 hidden publications took {hidden_publication:?}");
        println!("100000 live publications took {live_publication:?}");

        let contended = Handle(Arc::new(Mutex::new(fixture())), Arc::new(AtomicU64::new(0)));
        let guard = contended.0.lock().unwrap();
        let start = Instant::now();
        for index in 0..100_000 {
            contended.sample(std::hint::black_box(100.0), index, 0.5);
        }
        let contended_publication = start.elapsed();
        drop(guard);
        assert_eq!(contended.0.lock().unwrap().samples.len(), 3);
        println!("100000 contended publications took {contended_publication:?}");
    }
}
