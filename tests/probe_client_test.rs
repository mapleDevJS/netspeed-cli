// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! `--probe-url` client route: URL and identity validation, flag conflicts, HTTP
//! client policy, JSON shape, and failure behavior against controlled local endpoints.
//!
//! The first group needs no network. The binary-level group binds loopback sockets
//! and is ignored by default like the other socket tests (`just test-socket`).

use clap::Parser;
use netspeed_cli::cli::Args;
use netspeed_cli::probe::{normalize_url, parse_identity, server_for};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Output};
use std::time::{Duration, Instant};

const NETWORK_ERROR: i32 = 69;

#[test]
fn normalize_accepts_plain_http_addresses_only() {
    assert_eq!(
        normalize_url("http://127.0.0.1:8787/").unwrap(),
        "http://127.0.0.1:8787"
    );
    assert_eq!(
        normalize_url(" http://192.168.1.5:9000 ").unwrap(),
        "http://192.168.1.5:9000"
    );
    for bad in [
        "https://127.0.0.1:8787",
        "ftp://127.0.0.1",
        "http://user:pw@127.0.0.1:8787",
        "http://127.0.0.1:8787/upload.php",
        "http://127.0.0.1:8787/?x=1",
        "http://127.0.0.1:8787/#frag",
        "127.0.0.1:8787",
        "",
    ] {
        assert!(normalize_url(bad).is_err(), "{bad} must be rejected");
    }
}

#[test]
fn identity_must_be_a_compatible_probe() {
    let ok = br#"{"service":"netspeed-probe","api_version":1,"version":"0.1.0","limits":{}}"#;
    let target = parse_identity("http://127.0.0.1:1", ok).unwrap();
    assert_eq!(target.version, "0.1.0");
    assert_eq!(target.api_version, 1);

    let wrong_service = br#"{"service":"other","api_version":1,"version":"1"}"#;
    assert!(parse_identity("http://h", wrong_service).is_err());
    let future = br#"{"service":"netspeed-probe","api_version":2,"version":"9"}"#;
    let message = parse_identity("http://h", future).unwrap_err().to_string();
    assert!(message.contains("version 2"), "{message}");
    assert!(parse_identity("http://h", b"<html>404</html>").is_err());
}

#[test]
fn probe_server_has_no_location() {
    let target = parse_identity(
        "http://127.0.0.1:8787",
        br#"{"service":"netspeed-probe","api_version":1,"version":"0.1.0"}"#,
    )
    .unwrap();
    let server = server_for(&target);
    assert_eq!(server.id, "probe");
    assert_eq!(server.name, "127.0.0.1:8787");
    assert_eq!(server.url, "http://127.0.0.1:8787");
    assert!(server.distance.is_infinite());
    assert!(server.country.is_empty());
}

#[test]
fn probe_url_conflicts_with_other_target_and_share_options() {
    let probe = ["netspeed-cli", "--probe-url", "http://127.0.0.1:8787"];
    assert!(Args::try_parse_from(probe).is_ok());
    for extra in [
        vec!["--list"],
        vec!["--server-url", "http://127.0.0.1:1"],
        vec!["--server", "1"],
        vec!["--exclude", "1"],
        vec!["--share", "local"],
    ] {
        let args: Vec<&str> = probe.iter().copied().chain(extra.iter().copied()).collect();
        assert!(
            Args::try_parse_from(&args).is_err(),
            "--probe-url must conflict with {extra:?}"
        );
    }
}

#[test]
fn probe_mode_disables_redirects_and_proxies_only_when_selected() {
    let plain = Args::parse_from(["netspeed-cli"]);
    let probe = Args::parse_from(["netspeed-cli", "--probe-url", "http://127.0.0.1:8787"]);
    let settings = |args: &Args| {
        let resolved =
            netspeed_cli::config::resolve(args, &netspeed_cli::config::ConfigFile::Ignored)
                .unwrap();
        netspeed_cli::http::Settings::from(&resolved.config)
    };
    assert!(!settings(&plain).probe_mode, "default mode is unchanged");
    assert!(settings(&probe).probe_mode);
}

#[test]
fn json_carries_probe_target_only_for_probe_runs() {
    let mut result = netspeed_cli::types::TestResult::default();
    let plain = serde_json::to_value(&result).unwrap();
    assert!(plain.get("probe").is_none(), "default JSON is unchanged");
    result.probe = Some(netspeed_cli::types::ProbeTarget {
        url: "http://127.0.0.1:8787".into(),
        version: "0.1.0".into(),
        api_version: 1,
    });
    let json = serde_json::to_value(&result).unwrap();
    assert_eq!(json["probe"]["url"], "http://127.0.0.1:8787");
    assert_eq!(json["probe"]["api_version"], 1);
}

// ---------------------------------------------------------------------------
// Binary-level behavior against controlled local endpoints
// ---------------------------------------------------------------------------

fn netspeed(home: &Path, args: &[&str], envs: &[(&str, String)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_netspeed-cli"));
    command
        .args(args)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env("NO_COLOR", "1");
    for (key, value) in envs {
        command.env(key, value);
    }
    command.output().expect("run netspeed-cli")
}

/// Answer one connection with `response`, then report it through the returned handle.
fn serve_once(response: String) -> (String, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let handle = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buffer = [0u8; 2048];
            let _ = stream.read(&mut buffer);
            let _ = stream.write_all(response.as_bytes());
        }
    });
    (url, handle)
}

fn http_response(status: &str, extra: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n{body}",
        body.len()
    )
}

fn json_error(output: &Output) -> serde_json::Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout must be a JSON error envelope: {e}\n{}",
            String::from_utf8_lossy(&output.stdout)
        )
    })
}

fn assert_clear_probe_failure(output: &Output, needle: &str) {
    assert_eq!(output.status.code(), Some(NETWORK_ERROR));
    let json = json_error(output);
    assert_eq!(json["status"], "error");
    let message = json["error"]["message"].as_str().unwrap();
    assert!(message.contains(needle), "{message}");
    assert!(
        !message.contains("speedtest.net"),
        "no silent fallback: {message}"
    );
    assert!(json.get("download").is_none(), "no measurement is reported");
}

#[test]
#[ignore = "requires local socket binding"]
fn unavailable_probe_fails_without_fallback_or_proxy() {
    let home = tempfile::tempdir().unwrap();
    // A closed port, and a proxy listener that must never be contacted.
    let closed = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", closed.local_addr().unwrap());
    drop(closed);
    let proxy = TcpListener::bind("127.0.0.1:0").unwrap();
    proxy.set_nonblocking(true).unwrap();
    let proxy_url = format!("http://{}", proxy.local_addr().unwrap());

    let output = netspeed(
        home.path(),
        &["--probe-url", &url, "--format", "json", "--no-history"],
        &[
            ("HTTP_PROXY", proxy_url.clone()),
            ("http_proxy", proxy_url.clone()),
            ("ALL_PROXY", proxy_url),
        ],
    );
    assert_clear_probe_failure(&output, "could not be reached");
    assert!(
        proxy.accept().is_err(),
        "an ambient proxy must not be used in Probe mode"
    );
}

#[test]
#[ignore = "requires local socket binding"]
fn non_probe_endpoint_is_rejected_before_any_measurement() {
    let home = tempfile::tempdir().unwrap();
    for (response, needle) in [
        (http_response("404 Not Found", "", "nope"), "HTTP 404"),
        (
            http_response("200 OK", "", "<html>hello</html>"),
            "not a Netspeed Probe",
        ),
        (
            http_response(
                "200 OK",
                "",
                r#"{"service":"netspeed-probe","api_version":99,"version":"9.0.0"}"#,
            ),
            "version 99",
        ),
    ] {
        let (url, server) = serve_once(response);
        let output = netspeed(
            home.path(),
            &["--probe-url", &url, "--format", "json", "--no-history"],
            &[],
        );
        server.join().unwrap();
        assert_clear_probe_failure(&output, needle);
    }
}

#[test]
#[ignore = "requires local socket binding"]
fn redirects_are_reported_not_followed() {
    let home = tempfile::tempdir().unwrap();
    let elsewhere = TcpListener::bind("127.0.0.1:0").unwrap();
    elsewhere.set_nonblocking(true).unwrap();
    let target = format!(
        "http://{}/netspeed-probe/v1/identity",
        elsewhere.local_addr().unwrap()
    );
    let (url, server) = serve_once(http_response(
        "302 Found",
        &format!("Location: {target}\r\n"),
        "",
    ));
    let output = netspeed(
        home.path(),
        &["--probe-url", &url, "--format", "json", "--no-history"],
        &[],
    );
    server.join().unwrap();
    assert_clear_probe_failure(&output, "HTTP 302");
    assert!(
        elsewhere.accept().is_err(),
        "the redirect target was contacted"
    );
}

#[test]
#[ignore = "requires local socket binding"]
fn silent_probe_times_out_with_a_clear_error() {
    let home = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    // Accept and hold the connection open without answering.
    let holder = std::thread::spawn(move || {
        let held: Option<TcpStream> = listener.accept().ok().map(|(stream, _)| stream);
        std::thread::sleep(Duration::from_secs(8));
        drop(held);
    });
    let started = Instant::now();
    let output = netspeed(
        home.path(),
        &["--probe-url", &url, "--format", "json", "--no-history"],
        &[],
    );
    assert_clear_probe_failure(&output, "timed out");
    assert!(
        started.elapsed() < Duration::from_secs(8),
        "the identity request is bounded"
    );
    holder.join().unwrap();
}

#[test]
fn probe_with_raw_protocol_is_refused_before_any_request() {
    let home = tempfile::tempdir().unwrap();
    let output = netspeed(
        home.path(),
        &[
            "--probe-url",
            "http://127.0.0.1:9",
            "--protocol",
            "raw",
            "--format",
            "json",
            "--no-history",
        ],
        &[],
    );
    assert_ne!(output.status.code(), Some(0));
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("--protocol http"), "{text}");
}

#[test]
fn invalid_probe_urls_are_config_errors() {
    let home = tempfile::tempdir().unwrap();
    for bad in ["https://127.0.0.1:8787", "http://127.0.0.1:8787/upload.php"] {
        let output = netspeed(
            home.path(),
            &["--probe-url", bad, "--format", "json", "--no-history"],
            &[],
        );
        assert_ne!(output.status.code(), Some(0), "{bad}");
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("Invalid --probe-url"),
            "{bad}"
        );
    }
}
