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

// Compiled in, because `cargo test --test e2e_test` does not build examples.
#[allow(dead_code)]
#[path = "../examples/bench_server.rs"]
mod bench_server;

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

/// Start `bench_server` with these command-line options and return its address.
fn start_bench_server(options: &[&str]) -> std::net::SocketAddr {
    use clap::Parser;

    let options =
        bench_server::Options::try_parse_from([&["bench_server"], options].concat()).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || bench_server::serve(&listener, options));
    address
}

/// Send `request` on a new connection and read until `length` bytes arrived or reading failed.
fn exchange(
    address: std::net::SocketAddr,
    request: &[u8],
    length: usize,
) -> (Vec<u8>, std::io::Result<()>) {
    use std::io::{Read, Write};

    let mut stream = std::net::TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(2)))
        .unwrap();
    stream.write_all(request).unwrap();
    let mut response = vec![0; length];
    let mut received = 0;
    while received < length {
        match stream.read(&mut response[received..]) {
            Ok(0) => {
                response.truncate(received);
                return (response, Err(std::io::ErrorKind::UnexpectedEof.into()));
            }
            Ok(count) => received += count,
            Err(error) => {
                response.truncate(received);
                return (response, Err(error));
            }
        }
    }
    (response, Ok(()))
}

/// A raw TCP upload of `total` bytes, which count the command itself.
fn raw_upload(total: usize) -> Vec<u8> {
    let mut request = format!("HI\nUPLOAD {total} 0\n").into_bytes();
    request.resize("HI\n".len() + total, b'x');
    request
}

const RAW_HELLO: &str = "HELLO 2.5 (netspeed-cli bench_server)\n";

#[test]
#[ignore = "requires local socket binding"]
fn bench_server_without_options_answers_as_the_published_benchmarks_expect() {
    let address = start_bench_server(&[]);

    let expected = "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 10\r\n\
                    Cache-Control: no-store\r\nConnection: keep-alive\r\n\r\ntest=test\n";
    let (response, end) = exchange(
        address,
        b"GET /latency.txt HTTP/1.1\r\n\r\n",
        expected.len(),
    );
    end.unwrap();
    assert_eq!(String::from_utf8_lossy(&response), expected);

    let header = "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: 8000000\r\n\
                  Cache-Control: no-store\r\nConnection: keep-alive\r\n\r\n";
    let (response, end) = exchange(
        address,
        b"GET /random2000x2000.jpg HTTP/1.1\r\n\r\n",
        header.len() + 8_000_000,
    );
    end.unwrap();
    assert!(response.starts_with(header.as_bytes()));

    // The reply counts the whole command: "DOWNLOAD ", filler and a final newline.
    let (response, end) = exchange(
        address,
        b"HI\nDOWNLOAD 3000000\n",
        RAW_HELLO.len() + 3_000_000,
    );
    end.unwrap();
    assert!(response.starts_with(format!("{RAW_HELLO}DOWNLOAD ").as_bytes()));
    assert!(response.ends_with(b"\n"));

    let expected = format!("{RAW_HELLO}OK 20 ");
    let (response, end) = exchange(address, b"HI\nUPLOAD 20 0\n1234567\n", expected.len());
    end.unwrap();
    assert_eq!(String::from_utf8_lossy(&response), expected);
}

#[test]
#[ignore = "requires local socket binding"]
fn bench_server_rate_limits_each_connection_in_both_directions() {
    let address = start_bench_server(&["--rate", "1M"]);

    // 500 kB at 1 MB/s takes half a second. The last slice may arrive one pause early.
    let started = std::time::Instant::now();
    let (_, end) = exchange(address, b"HI\nDOWNLOAD 500000\n", RAW_HELLO.len() + 500_000);
    end.unwrap();
    let elapsed = started.elapsed().as_secs_f64();
    assert!((0.4..10.0).contains(&elapsed), "download took {elapsed} s");

    let upload = raw_upload(500_000);
    let started = std::time::Instant::now();
    let (_, end) = exchange(address, &upload, RAW_HELLO.len() + "OK 500000 ".len());
    end.unwrap();
    let elapsed = started.elapsed().as_secs_f64();
    assert!((0.4..10.0).contains(&elapsed), "upload took {elapsed} s");
}

#[test]
#[ignore = "requires local socket binding"]
fn http_download_on_a_slow_link_outlasts_the_timeout() {
    // The smallest test file takes 8 s at this rate, far longer than --timeout.
    let address = start_bench_server(&["--rate", "1M"]);

    let output = netspeed(
        &format!("http://{address}"),
        &[
            "--no-upload",
            "--timeout",
            "1",
            "--duration",
            "3s",
            "--format",
            "json",
        ],
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
}

#[test]
#[ignore = "requires local socket binding"]
fn bench_server_goes_silent_and_the_download_reports_missing_data() {
    let address = start_bench_server(&["--silent-after", "1M"]);

    let output = netspeed(
        &format!("http://{address}"),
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

#[test]
#[ignore = "requires local socket binding"]
fn bench_server_goes_silent_with_the_connection_open_over_raw_tcp() {
    let address = start_bench_server(&["--silent-after", "100K"]);
    let timed_out = |end: std::io::Result<()>| {
        // Unix and Windows name a read timeout differently. A closed connection is neither.
        let kind = end.unwrap_err().kind();
        assert!(
            matches!(
                kind,
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
            ),
            "{kind:?}"
        );
    };

    let (response, end) = exchange(address, b"HI\nDOWNLOAD 500000\n", 500_000);
    timed_out(end);
    assert_eq!(
        response.len(),
        RAW_HELLO.len() + "DOWNLOAD ".len() + 100_000
    );

    let upload = raw_upload(120_000);
    let (response, end) = exchange(address, &upload, 100);
    timed_out(end);
    assert_eq!(String::from_utf8_lossy(&response), RAW_HELLO);
}

#[test]
#[ignore = "requires local socket binding"]
fn bench_server_resets_connections_after_the_given_amount() {
    let address = start_bench_server(&["--reset-after", "100K"]);
    let raw_upload = raw_upload(120_000);
    let mut http_upload = b"POST /upload.php HTTP/1.1\r\nContent-Length: 120000\r\n\r\n".to_vec();
    http_upload.resize(http_upload.len() + 120_000, b'x');

    for request in [
        b"HI\nDOWNLOAD 500000\n".as_slice(),
        b"GET /random2000x2000.jpg HTTP/1.1\r\n\r\n",
        &raw_upload,
        &http_upload,
    ] {
        let (response, end) = exchange(address, request, 500_000);
        let name = String::from_utf8_lossy(&request[..18]);
        // A closed connection would be `UnexpectedEof`.
        assert_eq!(
            end.unwrap_err().kind(),
            std::io::ErrorKind::ConnectionReset,
            "{name}"
        );
        let is_download = request.len() < 100;
        assert_eq!(response.len() > 100_000, is_download, "{name}");
        assert!(response.len() < 101_000, "{name}: {}", response.len());
    }
}

/// Run one raw TCP phase against a server that resets connections one second into their data.
///
/// The rate keeps warm-up connections, which last at most 1 s, from using up the test data.
fn raw_phase_with_resets(skip_other: &str, every: &str) -> std::process::Output {
    let address = start_bench_server(&["--rate", "1M", "--reset-after", "1M", "--every", every]);
    netspeed(
        &format!("http://{address}"),
        &[
            "--protocol",
            "raw",
            skip_other,
            "--duration",
            "3s",
            "--format",
            "jsonl",
        ],
    )
}

/// Two of four streams broke, and the run still reports a result.
fn assert_two_broken_streams(output: &std::process::Output, phase: &str) {
    let (stdout, stderr) = (
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let warnings: Vec<_> = stderr.lines().collect();
    assert_eq!(warnings.len(), 2, "{stderr}");
    for warning in warnings {
        assert!(
            warning.starts_with(&format!("Warning: {phase} stream ")),
            "{stderr}"
        );
        // The system's own wording of the cause differs between platforms.
        assert!(warning.contains("(os error "), "{stderr}");
    }
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect(&stdout);
    assert_eq!(report["phases"][phase]["reason"], "2 of 4 streams failed");
    assert_eq!(report[format!("{phase}_confidence")], "low");
}

/// Every stream broke, so the run fails as it does over HTTP.
fn assert_all_streams_broken(output: &std::process::Output, phase: &str) {
    let (stdout, stderr) = (
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert_eq!(output.status.code(), Some(69), "{stdout}{stderr}");
    assert_eq!(stderr.lines().count(), 4, "{stderr}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect(&stdout);
    assert_eq!(report["error"]["code"], format!("{phase}_failed"));
}

#[test]
#[ignore = "requires local socket binding"]
fn raw_download_reports_the_streams_that_broke() {
    assert_two_broken_streams(&raw_phase_with_resets("--no-upload", "2"), "download");
}

#[test]
#[ignore = "requires local socket binding"]
fn raw_upload_reports_the_streams_that_broke() {
    assert_two_broken_streams(&raw_phase_with_resets("--no-download", "2"), "upload");
}

#[test]
#[ignore = "requires local socket binding"]
fn raw_download_fails_when_every_stream_broke() {
    assert_all_streams_broken(&raw_phase_with_resets("--no-upload", "1"), "download");
}

#[test]
#[ignore = "requires local socket binding"]
fn raw_upload_fails_when_every_stream_broke() {
    assert_all_streams_broken(&raw_phase_with_resets("--no-download", "1"), "upload");
}

#[test]
#[ignore = "requires local socket binding"]
fn raw_upload_without_any_confirmation_is_a_network_failure() {
    // The first command carries 524,288 bytes, so the client is waiting for its confirmation.
    for fault in ["--silent-after", "--reset-after"] {
        let address = start_bench_server(&[fault, "524K"]);
        let output = netspeed(
            &format!("http://{address}"),
            &[
                "--protocol",
                "raw",
                "--no-download",
                "--duration",
                "1s",
                "--format",
                "jsonl",
            ],
        );
        assert_all_streams_broken(&output, "upload");
    }
}

#[test]
#[ignore = "requires local socket binding"]
fn raw_streams_that_reach_their_deadline_are_not_failures() {
    // At this rate the deadline cuts off both a download command and an upload command.
    let address = start_bench_server(&["--rate", "1M"]);
    let output = netspeed(
        &format!("http://{address}"),
        &["--protocol", "raw", "--duration", "2s", "--format", "jsonl"],
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect(&stdout);
    for phase in ["download", "upload"] {
        assert_eq!(
            report["phases"][phase],
            serde_json::json!({"state": "completed"})
        );
        assert_eq!(report[format!("{phase}_confidence")], "high");
        assert_eq!(report[format!("{phase}_termination_reason")], "duration");
    }
}

#[test]
#[ignore = "requires local socket binding"]
fn bench_server_applies_faults_to_every_nth_connection_with_test_data() {
    let address = start_bench_server(&["--reset-after", "100K", "--every", "2"]);

    let survived: Vec<bool> = (0..4)
        .map(|_| {
            // Connections without test data, such as latency probes, do not count.
            exchange(address, b"HI\nPING 1\n", RAW_HELLO.len())
                .1
                .unwrap();
            let length = RAW_HELLO.len() + 500_000;
            exchange(address, b"HI\nDOWNLOAD 500000\n", length)
                .1
                .is_ok()
        })
        .collect();
    assert_eq!(survived, [true, false, true, false]);
}

#[test]
fn bench_server_help_shows_an_example_of_each_option() {
    use clap::CommandFactory;

    let help = bench_server::Options::command()
        .render_long_help()
        .to_string();
    // Join wrapped lines.
    let help = help.split_whitespace().collect::<Vec<_>>().join(" ");
    for example in [
        "e.g. --rate 1M",
        "e.g. --silent-after 1M",
        "e.g. --reset-after 1M",
        "e.g. --reset-after 1M --every 2",
    ] {
        assert!(help.contains(example), "{example} is missing in: {help}");
    }
}

/// Plain `netspeed-cli` and `--format dashboard` print the card report; the other reports
/// keep their own layout.
#[test]
#[ignore = "requires local socket binding"]
fn plain_run_prints_the_card_report() {
    let address = start_bench_server(&["--rate", "2M"]);
    let url = format!("http://{address}");
    let stderr = |format: &[&str]| {
        let output = netspeed(&url, &[&["--duration", "2s"][..], format].concat());
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(output.status.success(), "{stderr}");
        assert!(output.stdout.is_empty() || format.is_empty(), "{stderr}");
        stderr
    };

    for format in [&[][..], &["--format", "dashboard"]] {
        let report = stderr(format);
        for card in ["─ Latency ", "─ ↓ Download ", "─ ↑ Upload "] {
            assert!(report.contains(card), "{format:?}: {report}");
        }
        assert!(report.contains("for a power user"), "{format:?}: {report}");
        assert!(!report.contains("Profile:"), "{format:?}: {report}");
    }
    let detailed = stderr(&["--format", "detailed"]);
    assert!(detailed.contains("Profile: power-user"), "{detailed}");
    assert!(!detailed.contains("─ ↓ Download "), "{detailed}");
    let minimal = stderr(&["--minimal"]);
    assert!(
        minimal.contains("Test results\nMeasured results\n"),
        "{minimal}"
    );
}
