// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Test runner orchestration for download and upload bandwidth tests.
//!
//! This module provides a reusable template for running bandwidth tests,
//! eliminating the duplication between download and upload test orchestration
//! in `main.rs`. Both tests follow the same pattern:
//! 1. Set up progress tracking
//! 2. Spawn latency-under-load monitoring in background
//! 3. Run the actual bandwidth test
//! 4. Stop latency monitoring
//! 5. Aggregate results

use crate::error::Error;
use crate::presentation::Presentation;
use crate::progress::Tracker;
use crate::types::Server;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

/// Confidence level for the sustained throughput measurement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    /// High confidence: sufficient samples, no artificial caps hit and no failed streams
    High,
    /// Low confidence: too few samples, measurement was capped or a stream failed
    Low,
}

/// Why the measurement phase terminated (see [`crate::transport::TerminationReason`]).
pub use crate::transport::TerminationReason;

/// Trait for bandwidth test results - enables dependency injection and mocking.
pub trait TestMetrics: Send + Sync {
    fn avg_bps(&self) -> f64;
    fn peak_bps(&self) -> f64;
    fn total_bytes(&self) -> u64;
    fn duration_secs(&self) -> f64;
    fn speed_samples(&self) -> &[f64];
    fn latency_under_load(&self) -> Option<f64>;
    fn median_bps(&self) -> f64;
    fn p90_bps(&self) -> f64;
    fn sustained_bps(&self) -> f64;
    fn sample_count(&self) -> usize;
    fn confidence(&self) -> Confidence;
    fn termination_reason(&self) -> TerminationReason;
}

/// Result from a bandwidth test (download or upload).
#[derive(PartialEq, Debug, Clone, Serialize, Deserialize)]
pub struct TestRunResult {
    /// Average speed in bits per second
    pub avg_bps: f64,
    /// Peak speed in bits per second (single interval max)
    pub peak_bps: f64,
    /// Total bytes transferred
    pub total_bytes: u64,
    /// Number of measurement streams started.
    pub attempted_streams: usize,
    /// Number of measurement streams that returned an error or failed to join.
    pub failed_streams: usize,
    /// Duration of the test in seconds
    pub duration_secs: f64,
    /// Speed samples over time
    pub speed_samples: Vec<f64>,
    /// Average latency under load (ms), if measured
    pub latency_under_load: Option<f64>,
    /// Median speed in bits per second
    pub median_bps: f64,
    /// 90th percentile speed in bits per second
    pub p90_bps: f64,
    /// Sustained throughput (median of the P30-P90 trimmed band) - headline value
    pub sustained_bps: f64,
    /// Number of valid interval samples
    pub sample_count: usize,
    /// Confidence level of the sustained measurement
    pub confidence: Confidence,
    /// Reason the phase terminated
    pub termination_reason: TerminationReason,
    /// Transport used (`"http"` or `"raw_tcp"`)
    pub transport: String,
}

impl Default for TestRunResult {
    fn default() -> Self {
        Self {
            avg_bps: 0.0,
            peak_bps: 0.0,
            total_bytes: 0,
            attempted_streams: 0,
            failed_streams: 0,
            duration_secs: 0.0,
            speed_samples: Vec::new(),
            latency_under_load: None,
            median_bps: 0.0,
            p90_bps: 0.0,
            sustained_bps: 0.0,
            sample_count: 0,
            confidence: Confidence::Low,
            termination_reason: TerminationReason::MaxBytes,
            transport: "http".to_string(),
        }
    }
}

impl TestMetrics for TestRunResult {
    fn avg_bps(&self) -> f64 {
        self.avg_bps
    }

    fn peak_bps(&self) -> f64 {
        self.peak_bps
    }

    fn total_bytes(&self) -> u64 {
        self.total_bytes
    }

    fn duration_secs(&self) -> f64 {
        self.duration_secs
    }

    fn speed_samples(&self) -> &[f64] {
        &self.speed_samples
    }

    fn latency_under_load(&self) -> Option<f64> {
        self.latency_under_load
    }

    fn median_bps(&self) -> f64 {
        self.median_bps
    }

    fn p90_bps(&self) -> f64 {
        self.p90_bps
    }

    fn sustained_bps(&self) -> f64 {
        self.sustained_bps
    }

    fn sample_count(&self) -> usize {
        self.sample_count
    }

    fn confidence(&self) -> Confidence {
        self.confidence
    }

    fn termination_reason(&self) -> TerminationReason {
        self.termination_reason
    }
}

/// Run a bandwidth test with latency-under-load monitoring.
///
/// This is a template method that handles:
/// - Progress bar setup
/// - Background latency monitoring
/// - Test execution via the provided closure
/// - Result aggregation
///
/// # Arguments
///
/// * `client` - HTTP client to reuse (avoids creating a second connection pool)
/// * `server` - Server to test against
/// * `test_label` - Label for progress display (e.g., "Download", "Upload")
/// * `is_verbose` - Whether to show visible progress
/// * `test_fn` - Async closure that runs the actual bandwidth test
///
/// # Errors
///
/// Returns [`Error`] if the test fails.
pub async fn run_bandwidth_test<F, Fut>(
    client: reqwest::Client,
    server: &Server,
    test_label: &str,
    is_verbose: bool,
    test_fn: F,
) -> Result<TestRunResult, Error>
where
    F: FnOnce(Arc<Tracker>) -> Fut,
    Fut: std::future::Future<Output = Result<crate::bandwidth_loop::BandwidthResult, Error>>,
{
    run_bandwidth_test_with_display(
        client,
        server,
        test_label,
        is_verbose,
        crate::theme::Theme::Dark,
        false,
        test_fn,
    )
    .await
}

pub async fn run_bandwidth_test_with_display<F, Fut>(
    client: reqwest::Client,
    server: &Server,
    test_label: &str,
    show_progress: bool,
    theme: crate::theme::Theme,
    bytes: bool,
    test_fn: F,
) -> Result<TestRunResult, Error>
where
    F: FnOnce(Arc<Tracker>) -> Fut,
    Fut: std::future::Future<Output = Result<crate::bandwidth_loop::BandwidthResult, Error>>,
{
    run_bandwidth_test_presented(
        client,
        server,
        test_label,
        show_progress,
        theme,
        bytes,
        Presentation::discard(),
        test_fn,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn run_bandwidth_test_presented<F, Fut>(
    client: reqwest::Client,
    server: &Server,
    test_label: &str,
    show_progress: bool,
    theme: crate::theme::Theme,
    bytes: bool,
    output: Presentation,
    test_fn: F,
) -> Result<TestRunResult, Error>
where
    F: FnOnce(Arc<Tracker>) -> Fut,
    Fut: std::future::Future<Output = Result<crate::bandwidth_loop::BandwidthResult, Error>>,
{
    let tracker = if show_progress {
        Tracker::with_display(
            test_label,
            indicatif::ProgressDrawTarget::stderr_with_hz(10),
            theme,
            bytes,
        )
    } else {
        Tracker::hidden(test_label)
    };
    let progress = Arc::new(tracker.with_output(output));
    let display_worker = DisplayWorker::start(&progress, show_progress);

    // Set up latency-under-load monitoring
    let latency_samples = Arc::new(Mutex::new(Vec::new()));
    let stop_signal = Arc::new(AtomicBool::new(false));

    let ping_url = server.url.clone();
    let samples_clone = Arc::clone(&latency_samples);
    let stop_clone = Arc::clone(&stop_signal);
    // Poll monitoring in this future: errors and cancellation drop the in-flight
    // request immediately instead of detaching a background task.
    let monitoring =
        crate::servers::measure_latency_under_load(client, ping_url, samples_clone, stop_clone);
    tokio::pin!(monitoring);
    let test_start = std::time::Instant::now();
    let outcome = tokio::select! {
        biased;
        _ = &mut monitoring => Err(Error::context("latency monitor stopped unexpectedly")),
        result = test_fn(Arc::clone(&progress)) => result,
    };
    stop_signal.store(true, std::sync::atomic::Ordering::Release);
    let duration = test_start.elapsed().as_secs_f64();
    drop(display_worker);
    let bw_result = outcome?;
    progress.finish(
        bw_result.avg_bps / 1_000_000.0,
        bw_result.total_bytes,
        theme,
    );

    // Calculate average latency under load
    let latency_under_load = {
        let lock = latency_samples
            .lock()
            .map_err(|e| Error::context(format!("latency samples lock poisoned: {e}")))?;
        if lock.is_empty() {
            None
        } else {
            // Safe: latency sample count is small (≤100), well under 2^53.
            Some(lock.iter().sum::<f64>() / lock.len() as f64)
        }
    };

    // Calculate percentile-based metrics from speed samples. Warm-up bytes
    // are never recorded, so speed_samples contains measurement intervals only.
    let (median_bps, p90_bps, sustained_bps, sample_count, confidence) =
        calculate_percentile_metrics(
            &bw_result.speed_samples,
            bw_result.termination_reason,
            bw_result.failed_streams,
        );

    Ok(TestRunResult {
        avg_bps: bw_result.avg_bps,
        peak_bps: bw_result.peak_bps,
        total_bytes: bw_result.total_bytes,
        attempted_streams: bw_result.attempted_streams,
        failed_streams: bw_result.failed_streams,
        duration_secs: duration,
        speed_samples: bw_result.speed_samples,
        latency_under_load,
        median_bps,
        p90_bps,
        sustained_bps,
        sample_count,
        confidence,
        termination_reason: bw_result.termination_reason,
        transport: bw_result.transport.to_string(),
    })
}

/// Calculate percentile-based throughput metrics from interval samples.
///
/// Methodology (see README "Measurement methodology"):
/// 1. Warm-up samples are excluded by the caller: `speed_samples` only
///    contains measurement-phase intervals.
/// 2. All measurement samples are kept, including zero-throughput stalls;
///    stalls fall in the trimmed bottom band unless they exceed 30% of samples.
/// 3. Sort samples, discard the bottom 30% (slow-start / congestion dips)
///    and top 10% (burst-credit spikes), then take the median of the
///    remaining middle band as the sustained throughput. The median, not a
///    high percentile: on a bursty series a P90 of the band lands in the upper
///    tail and reads well above what the phase delivered (issue #135).
/// 4. Fewer than 5 samples cannot support trimming: sustained falls back to
///    the median and confidence is Low. Confidence is also Low when the byte
///    cap ended the phase (`MaxBytes`), fewer than 10 samples are available, or
///    a stream failed: the samples then cover fewer streams than configured.
fn calculate_percentile_metrics(
    samples: &[f64],
    termination_reason: TerminationReason,
    failed_streams: usize,
) -> (f64, f64, f64, usize, Confidence) {
    let sample_count = samples.len();
    if sample_count == 0 {
        return (0.0, 0.0, 0.0, 0, Confidence::Low);
    }

    let mut sorted: Vec<f64> = samples.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

    let median_bps = percentile(&sorted, 0.5);
    let p90_bps = percentile(&sorted, 0.9);

    let sustained_bps = if sample_count >= 5 {
        let lower_idx = ((sample_count as f64 * 0.3).ceil() as usize).min(sample_count - 1);
        let upper_idx = ((sample_count as f64 * 0.9).floor() as usize).min(sample_count - 1);
        if lower_idx < upper_idx {
            percentile(&sorted[lower_idx..=upper_idx], 0.5)
        } else {
            median_bps
        }
    } else {
        median_bps
    };

    let confidence = if sample_count >= 10
        && termination_reason != TerminationReason::MaxBytes
        && failed_streams == 0
    {
        Confidence::High
    } else {
        Confidence::Low
    };

    (median_bps, p90_bps, sustained_bps, sample_count, confidence)
}

/// Calculate the p-th percentile (0.0 to 1.0) of a sorted slice.
fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = (p * (sorted.len() - 1) as f64).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

struct DisplayWorker {
    progress: Arc<Tracker>,
    worker: Option<std::thread::JoinHandle<()>>,
}
impl DisplayWorker {
    fn start(progress: &Arc<Tracker>, enabled: bool) -> Self {
        let display = Arc::clone(progress);
        let worker = enabled
            .then(|| {
                std::thread::Builder::new()
                    .name("netspeed-progress".into())
                    .spawn(move || {
                        while !display.is_done() {
                            display.render_latest();
                            std::thread::park_timeout(std::time::Duration::from_millis(100));
                        }
                    })
                    .ok()
            })
            .flatten();
        Self {
            progress: Arc::clone(progress),
            worker,
        }
    }
}
impl Drop for DisplayWorker {
    fn drop(&mut self) {
        self.progress.mark_done();
        if let Some(worker) = self.worker.take() {
            worker.thread().unpark();
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_worker_drop_stops_the_worker_and_releases_its_tracker() {
        let tracker = Arc::new(Tracker::hidden("Download"));
        let worker = DisplayWorker::start(&tracker, true);
        drop(worker);
        assert!(tracker.is_done());
        assert_eq!(Arc::strong_count(&tracker), 1);
    }

    #[test]
    fn test_test_run_result_structure() {
        let result = TestRunResult {
            avg_bps: 100_000_000.0,
            peak_bps: 120_000_000.0,
            total_bytes: 10_000_000,
            attempted_streams: 0,
            failed_streams: 0,
            duration_secs: 1.0,
            speed_samples: vec![100_000_000.0],
            latency_under_load: Some(15.0),
            ..Default::default()
        };
        assert!((result.avg_bps - 100_000_000.0).abs() < f64::EPSILON);
        assert!((result.peak_bps - 120_000_000.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_test_run_result_default_values() {
        let result = TestRunResult::default();
        assert!(result.avg_bps.abs() < f64::EPSILON);
        assert!(result.peak_bps.abs() < f64::EPSILON);
        assert_eq!(result.total_bytes, 0);
        assert!(result.duration_secs.abs() < f64::EPSILON);
        assert!(result.speed_samples.is_empty());
        assert!(result.latency_under_load.is_none());
    }

    #[test]
    fn test_test_run_result_default_explicit() {
        let result = TestRunResult {
            avg_bps: 0.0,
            peak_bps: 0.0,
            total_bytes: 0,
            attempted_streams: 0,
            failed_streams: 0,
            duration_secs: 0.0,
            speed_samples: Vec::new(),
            latency_under_load: None,
            ..Default::default()
        };
        assert_eq!(result, TestRunResult::default());
    }

    #[test]
    fn test_test_run_result_with_samples() {
        let samples = vec![50_000_000.0, 75_000_000.0, 100_000_000.0];
        let result = TestRunResult {
            avg_bps: 75_000_000.0,
            peak_bps: 100_000_000.0,
            total_bytes: 5_000_000,
            attempted_streams: 0,
            failed_streams: 0,
            duration_secs: 0.5,
            speed_samples: samples.clone(),
            latency_under_load: Some(12.0),
            ..Default::default()
        };
        assert_eq!(result.speed_samples, samples);
        assert_eq!(result.speed_samples.len(), 3);
    }

    #[test]
    fn test_test_run_result_peak_greater_than_average() {
        let result = TestRunResult {
            avg_bps: 100_000_000.0,
            peak_bps: 150_000_000.0,
            total_bytes: 8_000_000,
            attempted_streams: 0,
            failed_streams: 0,
            duration_secs: 0.8,
            speed_samples: vec![100_000_000.0],
            latency_under_load: None,
            ..Default::default()
        };
        assert!(result.peak_bps > result.avg_bps);
    }

    #[test]
    fn test_test_metrics_impl_returns_correct_values() {
        let result = TestRunResult {
            avg_bps: 75_000_000.0,
            peak_bps: 100_000_000.0,
            total_bytes: 5_000_000,
            attempted_streams: 0,
            failed_streams: 0,
            duration_secs: 0.5,
            speed_samples: vec![50_000_000.0, 75_000_000.0, 100_000_000.0],
            latency_under_load: Some(12.0),
            ..Default::default()
        };
        assert!((result.avg_bps() - 75_000_000.0).abs() < f64::EPSILON);
        assert!((result.peak_bps() - 100_000_000.0).abs() < f64::EPSILON);
        assert_eq!(result.total_bytes(), 5_000_000);
        assert!((result.duration_secs() - 0.5).abs() < f64::EPSILON);
        assert_eq!(result.speed_samples().len(), 3);
        assert_eq!(result.latency_under_load(), Some(12.0));
    }

    #[test]
    fn test_test_metrics_impl_default() {
        let result = TestRunResult::default();
        assert!(result.avg_bps().abs() < f64::EPSILON);
        assert!(result.peak_bps().abs() < f64::EPSILON);
        assert_eq!(result.total_bytes(), 0);
        assert!(result.duration_secs().abs() < f64::EPSILON);
        assert!(result.speed_samples().is_empty());
        assert!(result.latency_under_load().is_none());
    }

    #[test]
    fn percentile_metrics_empty_samples() {
        let (median, p90, sustained, count, confidence) =
            calculate_percentile_metrics(&[], TerminationReason::Duration, 0);
        assert_eq!((median, p90, sustained, count), (0.0, 0.0, 0.0, 0));
        assert_eq!(confidence, Confidence::Low);
    }

    #[test]
    fn percentile_metrics_all_zero_samples() {
        let (median, p90, sustained, count, confidence) = calculate_percentile_metrics(
            &[0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            TerminationReason::Duration,
            0,
        );
        assert_eq!((median, p90, sustained), (0.0, 0.0, 0.0));
        assert_eq!(count, 6);
        assert_eq!(confidence, Confidence::Low);
    }

    #[test]
    fn percentile_metrics_fewer_than_five_falls_back_to_median() {
        let samples = [10.0, 20.0, 30.0, 40.0];
        let (median, _p90, sustained, count, confidence) =
            calculate_percentile_metrics(&samples, TerminationReason::Duration, 0);
        assert_eq!(median, 30.0);
        assert_eq!(sustained, median);
        assert_eq!(count, 4);
        assert_eq!(confidence, Confidence::Low);
    }

    #[test]
    fn percentile_metrics_capped_run_has_low_confidence() {
        let samples: Vec<f64> = (0..20).map(|i| 100.0 + i as f64).collect();
        let (_median, _p90, _sustained, count, confidence) =
            calculate_percentile_metrics(&samples, TerminationReason::MaxBytes, 0);
        assert_eq!(count, 20);
        assert_eq!(confidence, Confidence::Low);
    }

    #[test]
    fn percentile_metrics_trims_bottom_and_top_bands() {
        // 10 samples 10..=100 step 10 with the last replaced by a 10_000 spike:
        // median 60, raw P90 90. The middle band after trimming the bottom 30% and
        // top 10% is sorted indices 3..=9 (40, 50, 60, 70, 80, 90, 10_000); its
        // median is slice index round(0.5 * 6) = 3 -> 70. The sustained value must
        // ignore the bottom stalls and not move with the spike.
        let mut samples: Vec<f64> = (1..=10).map(|i| i as f64 * 10.0).collect();
        samples[9] = 10_000.0; // burst spike in top band
        let (median, p90, sustained, _count, confidence) =
            calculate_percentile_metrics(&samples, TerminationReason::Duration, 0);
        assert_eq!(median, 60.0);
        assert_eq!(p90, 90.0);
        assert_eq!(sustained, 70.0);
        assert_eq!(confidence, Confidence::High);
    }

    #[test]
    fn percentile_metrics_match_the_methodology_worked_example() {
        // docs/METHODOLOGY.md "Worked example": n = 12, retained slice
        // [80, 100, 110, 120, 130, 140, 150], sustained = slice index 3 = 120.
        let samples = [
            0.0, 20.0, 40.0, 60.0, 80.0, 100.0, 110.0, 120.0, 130.0, 140.0, 150.0, 200.0,
        ];
        let (median, p90, sustained, count, confidence) =
            calculate_percentile_metrics(&samples, TerminationReason::Duration, 0);
        assert_eq!((median, p90, sustained, count), (110.0, 150.0, 120.0, 12));
        assert_eq!(confidence, Confidence::High);
    }

    #[test]
    fn percentile_metrics_sustained_ignores_a_minority_of_burst_windows() {
        // 32 windows at 1_000 and 8 burst windows at 3_000 (20%): the phase averages
        // 1_400. The band is sorted indices 12..=36, 20 low and 5 burst windows; its
        // median is a low window. The old P90 of the band was a burst window (3_000).
        let samples: Vec<f64> = (0..40)
            .map(|i| if i % 5 == 4 { 3_000.0 } else { 1_000.0 })
            .collect();
        let (_median, p90, sustained, _count, _confidence) =
            calculate_percentile_metrics(&samples, TerminationReason::Duration, 0);
        assert_eq!(p90, 3_000.0);
        assert_eq!(sustained, 1_000.0);
    }

    #[test]
    fn percentile_metrics_sustained_tracks_a_steady_series() {
        let steady: Vec<f64> = (0..40).map(|i| 1_000.0 + f64::from(i % 5)).collect();
        let (_median, _p90, sustained, _count, _confidence) =
            calculate_percentile_metrics(&steady, TerminationReason::Duration, 0);
        assert!(
            (1_000.0..=1_004.0).contains(&sustained),
            "sustained={sustained}"
        );
    }

    #[test]
    fn percentile_metrics_include_stalls_in_sample_count() {
        let samples = [
            0.0, 0.0, 100.0, 100.0, 100.0, 100.0, 100.0, 100.0, 100.0, 100.0,
        ];
        let (median, p90, sustained, count, _confidence) =
            calculate_percentile_metrics(&samples, TerminationReason::Duration, 0);
        assert_eq!(count, 10);
        assert_eq!(median, 100.0);
        assert_eq!(p90, 100.0);
        assert_eq!(sustained, 100.0);
    }
}
