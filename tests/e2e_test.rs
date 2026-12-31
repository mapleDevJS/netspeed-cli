// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! End-to-end integration test with full mocked speedtest flow.
//!
//! Tests the complete pipeline: server selection, ping test, and
//! bandwidth measurement against a mock server.

use netspeed_cli::common;
use netspeed_cli::download::{self, build_test_url, extract_base_url};
use netspeed_cli::progress::Tracker;
use netspeed_cli::servers::{ping_test, select_best_server};
use netspeed_cli::types::Server;
use netspeed_cli::upload;
use reqwest::Client;
use std::sync::Arc;
use wiremock::matchers::{method, path_regex};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Build a mock speedtest.net server that responds to all endpoints.
async fn create_mock_speedtest_server() -> MockServer {
    let mock = MockServer::start().await;

    // Ping endpoint lives alongside upload.php in the same directory.
    Mock::given(method("GET"))
        .and(path_regex(".*/latency\\.txt$"))
        .respond_with(ResponseTemplate::new(200).set_body_string("OK"))
        .mount(&mock)
        .await;

    // Download endpoints (random*.jpg)
    Mock::given(method("GET"))
        .and(path_regex(".*random.*"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![0u8; 1024 * 256]))
        .mount(&mock)
        .await;

    // Upload endpoint
    Mock::given(method("POST"))
        .and(path_regex(".*/upload\\.php$"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string("OK")
                .set_delay(std::time::Duration::from_millis(200)),
        )
        .mount(&mock)
        .await;

    mock
}

#[tokio::test]
#[ignore = "requires local socket binding"]
async fn test_e2e_full_speedtest_flow() {
    let mock = create_mock_speedtest_server().await;
    let mock_url = mock.uri();

    // Create a server pointing to our mock
    let server = Server {
        id: "9999".to_string(),
        url: format!("{mock_url}/upload.php"),
        name: "E2E Test Server".to_string(),
        sponsor: "Test ISP".to_string(),
        country: "US".to_string(),
        lat: 40.0,
        lon: -74.0,
        distance: 50.0,
    };

    // Step 1: Select best server (single server in our case)
    let servers = vec![server.clone()];
    let selected = select_best_server(&servers).expect("Should select server");
    assert_eq!(selected.id, "9999");

    // Step 2: Create HTTP client
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .expect("Should create client");

    // Step 3: Run ping test
    let ping_result = ping_test(&client, &selected)
        .await
        .expect("Ping should succeed");
    let (avg_latency, _jitter, _packet_loss, _samples) = ping_result;
    assert!(avg_latency > 0.0, "Latency should be positive");
    assert!(avg_latency < 1000.0, "Local latency should be reasonable");

    // Step 4: Run download test
    let progress = Arc::new(Tracker::with_target(
        "Download",
        indicatif::ProgressDrawTarget::hidden(),
    ));
    let dl_result = download::run(&client, &selected, true, progress.clone())
        .await
        .expect("Download should succeed");
    assert!(dl_result.avg_bps > 0.0, "Download speed should be positive");
    assert!(
        dl_result.total_bytes > 0,
        "Should have downloaded some bytes"
    );
    assert!(
        !dl_result.speed_samples.is_empty(),
        "Should have speed samples"
    );

    // Step 5: Run upload test
    let progress = Arc::new(Tracker::with_target(
        "Upload",
        indicatif::ProgressDrawTarget::hidden(),
    ));
    let ul_result = upload::run(&client, &selected, true, progress.clone())
        .await
        .expect("Upload should succeed");
    assert!(ul_result.avg_bps > 0.0, "Upload speed should be positive");
    assert!(ul_result.total_bytes > 0, "Should have uploaded some bytes");
    assert!(
        !ul_result.speed_samples.is_empty(),
        "Should have speed samples"
    );
}

#[tokio::test]
#[ignore = "requires local socket binding"]
async fn test_e2e_download_only() {
    let mock = create_mock_speedtest_server().await;
    let server = Server {
        id: "1".to_string(),
        url: format!("{}/upload.php", mock.uri()),
        name: "Test".to_string(),
        sponsor: "Test".to_string(),
        country: "US".to_string(),
        lat: 0.0,
        lon: 0.0,
        distance: 0.0,
    };
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .expect("Should create client");

    let progress = Arc::new(Tracker::with_target(
        "Download",
        indicatif::ProgressDrawTarget::hidden(),
    ));
    let result = download::run(&client, &server, true, progress).await;
    assert!(result.is_ok());
    let result = result.unwrap();
    assert!(result.avg_bps > 0.0);
    assert!(result.total_bytes > 0);
    assert!(!result.speed_samples.is_empty());
}

#[tokio::test]
#[ignore = "requires local socket binding"]
async fn test_e2e_upload_only() {
    let mock = create_mock_speedtest_server().await;
    let server = Server {
        id: "1".to_string(),
        url: format!("{}/upload.php", mock.uri()),
        name: "Test".to_string(),
        sponsor: "Test".to_string(),
        country: "US".to_string(),
        lat: 0.0,
        lon: 0.0,
        distance: 0.0,
    };
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .expect("Should create client");

    let progress = Arc::new(Tracker::with_target(
        "Upload",
        indicatif::ProgressDrawTarget::hidden(),
    ));
    let result = upload::run(&client, &server, true, progress).await;
    assert!(result.is_ok());
    let result = result.unwrap();
    assert!(result.avg_bps > 0.0);
    assert!(result.total_bytes > 0);
    assert!(!result.speed_samples.is_empty());
}

#[test]
fn test_url_construction_e2e() {
    let server_url = "http://localhost:8080/upload.php";
    let base = extract_base_url(server_url);
    assert_eq!(base, "http://localhost:8080");

    let url0 = build_test_url(server_url, 0);
    assert!(url0.ends_with("/random0.txt") || url0.starts_with("http://localhost:8080"));
}

#[test]
fn test_bandwidth_calculation_e2e() {
    // Verify that bandwidth calculation is consistent
    let bytes = 1_000_000u64;
    let secs = 1.0f64;
    let bps = common::calculate_bandwidth(bytes, secs);
    assert!((bps - 8_000_000.0).abs() < f64::EPSILON); // 1MB in 1s = 8Mbps
}

/// Run the real binary against `url` with piped output, so there is no live display.
fn netspeed(url: &str, args: &[&str]) -> std::process::Output {
    let home = tempfile::tempdir().unwrap();
    std::process::Command::new(env!("CARGO_BIN_EXE_netspeed-cli"))
        .args(["--server-url", url, "--no-history"])
        .args(args)
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join("config"))
        .env("XDG_DATA_HOME", home.path().join("data"))
        .env("NO_COLOR", "1")
        .output()
        .expect("run netspeed-cli")
}

/// Serve downloads, but drop one connection unanswered 1.3 s after the first download request.
///
/// A raw listener, because `wiremock` cannot close a connection without answering.
/// Warm-up lasts at most 1 s, so with `--duration 2s` the drop always hits a measured stream.
fn serve_with_one_dropped_download() -> String {
    use std::io::{Read, Write};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let first_download = Arc::new(Mutex::new(None::<Instant>));
    let dropped = Arc::new(AtomicBool::new(false));
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let first_download = Arc::clone(&first_download);
            let dropped = Arc::clone(&dropped);
            std::thread::spawn(move || {
                let mut request = [0u8; 2048];
                let count = stream.read(&mut request).unwrap_or(0);
                let is_download = String::from_utf8_lossy(&request[..count]).contains("random");
                let mut body = b"OK".to_vec();
                if is_download {
                    let elapsed = first_download
                        .lock()
                        .unwrap()
                        .get_or_insert_with(Instant::now)
                        .elapsed();
                    if elapsed > Duration::from_millis(1300)
                        && !dropped.swap(true, Ordering::SeqCst)
                    {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                    body = vec![0; 256 * 1024];
                }
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            });
        }
    });
    url
}

#[test]
#[ignore = "requires local socket binding"]
fn failed_stream_reports_its_cause_on_stderr_without_a_live_display() {
    // The error names the whole URL; a long one must not push the cause out of the warning.
    let url = format!(
        "{}/{}",
        serve_with_one_dropped_download(),
        "speedtest/".repeat(12)
    );
    let output = netspeed(
        &url,
        &["--no-upload", "--duration", "2s", "--format", "json"],
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let warnings: Vec<_> = stderr
        .lines()
        .filter(|line| line.starts_with("Warning: download stream "))
        .collect();
    assert_eq!(warnings.len(), 1, "{stderr}");
    assert!(
        warnings[0].ends_with("; caused by: connection closed before message completed"),
        "{stderr}"
    );
    serde_json::from_slice::<serde_json::Value>(&output.stdout).expect("stdout is only JSON");
}

/// Answer every request, but go silent partway through each download with the connection open.
fn serve_with_stalling_downloads() -> String {
    use std::io::{Read, Write};

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            std::thread::spawn(move || {
                let mut request = [0u8; 2048];
                let count = stream.read(&mut request).unwrap_or(0);
                if String::from_utf8_lossy(&request[..count]).contains("random") {
                    let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 8000000\r\n\r\n");
                    let _ = stream.write_all(&[0; 1000]);
                    // Returns when the client hangs up.
                    let _ = stream.read(&mut request);
                } else {
                    let _ = stream.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK",
                    );
                }
            });
        }
    });
    url
}

#[test]
#[ignore = "requires local socket binding"]
fn timeout_flag_limits_how_long_a_download_may_stall() {
    // The phase ends before the default limit of 10 s, so only the flag can cause this error.
    // 2 s is longer than the warm-up, so the stall is always in a measured stream.
    let output = netspeed(
        &serve_with_stalling_downloads(),
        &[
            "--no-upload",
            "--timeout",
            "2",
            "--duration",
            "5s",
            "--format",
            "json",
        ],
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(69), "{stdout}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect(&stdout);
    assert_eq!(
        report["error"]["message"],
        "Download test failed: no data from the server for 2 s; --timeout sets this limit"
    );
}

#[tokio::test]
#[ignore = "requires local socket binding"]
async fn http_fallback_warns_on_stderr_and_keeps_csv_clean() {
    let mock = create_mock_speedtest_server().await;
    let output = netspeed(
        &mock.uri(),
        &[
            "--protocol",
            "auto",
            "--no-upload",
            "--duration",
            "1s",
            "--format",
            "csv",
        ],
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stderr}");
    assert_eq!(
        stderr
            .matches("Warning: raw TCP transport unavailable")
            .count(),
        1,
        "{stderr}"
    );
    assert!(!stdout.contains("Warning"), "{stdout}");
    let mut rows = csv::ReaderBuilder::new()
        .has_headers(false)
        .from_reader(output.stdout.as_slice());
    let rows: Vec<_> = rows.records().collect::<Result<_, _>>().expect(&stdout);
    // The field names, then one result.
    assert_eq!(rows.len(), 2, "{stdout}");
    assert_eq!((&rows[0][0], &rows[1][0]), ("server_id", "explicit"));
}
