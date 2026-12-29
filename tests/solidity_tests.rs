// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Unit tests for the newly introduced SOLID abstractions.

use netspeed_cli::config::{Config, ConfigFile, resolve};
use netspeed_cli::orchestrator::Orchestrator;
use netspeed_cli::{
    http_client::ReqwestClient, output_strategy, phase_runner::DefaultPhaseRunner,
    result_processor::DefaultResultProcessor,
};

#[tokio::test]
async fn test_http_client_impl_rejects_invalid_url_without_network() {
    let config = Config::default();
    let settings = netspeed_cli::http::Settings::from(&config);
    let client = netspeed_cli::http::create_client(&settings).expect("client creation");
    let wrapper = ReqwestClient(client.clone());
    let result = wrapper.get("not a url").await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_phase_runner_stops_after_an_early_exit() {
    // A dry run ends in the first phase, so no later phase can reach the network.
    let args = netspeed_cli::cli::Args {
        dry_run: true,
        ..Default::default()
    };
    let resolved = resolve(&args, &ConfigFile::Ignored).expect("configuration");
    let orch = Orchestrator::from_resolved(&args, resolved.config).expect("orchestrator");
    let runner = DefaultPhaseRunner::new();
    runner.run_all(&orch).await.expect("a dry run succeeds");
}

#[test]
fn test_result_processor_defaults() {
    let mut result = netspeed_cli::types::TestResult::default();
    let profile = netspeed_cli::profiles::UserProfile::PowerUser;
    let processor = DefaultResultProcessor;
    processor.process(&mut result, profile);
    // After processing, grade fields should be Some (even if values are None they become None)
    assert!(result.overall_grade.is_none()); // because ping etc are None, overall stays None
    // Ensure no panic and method is callable
}

#[test]
fn test_output_strategy_resolver() {
    let config = Config::default();
    // Resolve to an OutputFormat using the helper
    let dummy_dl = netspeed_cli::task_runner::TestRunResult {
        avg_bps: 0.0,
        peak_bps: 0.0,
        total_bytes: 0,
        attempted_streams: 0,
        failed_streams: 0,
        duration_secs: 0.0,
        speed_samples: vec![],
        latency_under_load: None,
        ..Default::default()
    };
    let dummy_ul = dummy_dl.clone();
    let format = output_strategy::resolve_output_format(
        &config,
        &dummy_dl,
        &dummy_ul,
        std::time::Duration::from_secs(0),
    );
    // Ensure we obtained a formatter and can call format on a dummy result.
    let result = netspeed_cli::types::TestResult::default();
    format
        .format(&result, false)
        .expect("an empty result is still printable");
}
