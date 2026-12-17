// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Binary-level tests for `--methodology` and `--share`.
//!
//! The first group needs no network. The last test starts the `bench_server`
//! example on loopback and is ignored by default like the other socket tests
//! (`just test-socket`).

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

const CONFIG_ERROR: i32 = 65;
const USAGE_ERROR: i32 = 64;

/// Run the binary with an empty HOME so no developer config file interferes.
fn netspeed(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_netspeed-cli"))
        .args(args)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env("NO_COLOR", "1")
        .output()
        .expect("run netspeed-cli")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn methodology_flag_prints_version_and_document_location() {
    let home = tempfile::tempdir().unwrap();
    let output = netspeed(home.path(), &["--methodology"]);
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains(netspeed_cli::methodology::METHODOLOGY_VERSION));
    let expected_release_url = format!(
        "Document: https://github.com/mapleDevJS/netspeed-cli/blob/v{}/docs/METHODOLOGY.md",
        env!("CARGO_PKG_VERSION")
    );
    assert!(text.lines().any(|line| line == expected_release_url));
    assert!(text.contains("exact checkout"));
    assert!(text.contains("methodology_version"));
}

#[test]
fn methodology_reference_matches_the_emitted_version() {
    let doc = include_str!("../docs/METHODOLOGY.md");
    let declarations: Vec<_> = doc
        .lines()
        .filter_map(|line| {
            line.strip_prefix("**Measurement methodology version: ")
                .and_then(|version| version.split_once(".**"))
                .map(|(version, _)| version)
        })
        .collect();
    assert_eq!(
        declarations,
        [netspeed_cli::methodology::METHODOLOGY_VERSION]
    );
}

#[test]
fn share_url_without_endpoint_fails_immediately_with_a_config_error() {
    let home = tempfile::tempdir().unwrap();
    let started = std::time::Instant::now();
    let output = netspeed(home.path(), &["--share=url"]);
    assert_eq!(
        output.status.code(),
        Some(CONFIG_ERROR),
        "{}",
        stderr(&output)
    );
    assert!(stderr(&output).contains("--share=url requires a share endpoint"));
    assert!(
        started.elapsed() < std::time::Duration::from_secs(5),
        "must fail before any test or network access"
    );
}

#[test]
fn share_with_a_plain_http_remote_endpoint_is_rejected_up_front() {
    let home = tempfile::tempdir().unwrap();
    let output = netspeed(
        home.path(),
        &["--share", "--share-endpoint", "http://share.example"],
    );
    assert_eq!(
        output.status.code(),
        Some(CONFIG_ERROR),
        "{}",
        stderr(&output)
    );
    assert!(stderr(&output).contains("must use https"));
}

#[test]
fn share_with_an_unreadable_signing_key_is_rejected_up_front() {
    let home = tempfile::tempdir().unwrap();
    let missing = home.path().join("no-such-key");
    let output = netspeed(
        home.path(),
        &[
            "--share=local",
            "--share-sign-key",
            missing.to_str().unwrap(),
        ],
    );
    assert_eq!(
        output.status.code(),
        Some(CONFIG_ERROR),
        "{}",
        stderr(&output)
    );
    assert!(stderr(&output).contains("signing key"));
}

#[test]
fn share_options_without_share_are_a_usage_error() {
    let home = tempfile::tempdir().unwrap();
    let output = netspeed(home.path(), &["--share-anonymize"]);
    assert_eq!(output.status.code(), Some(USAGE_ERROR));
    let output = netspeed(home.path(), &["--share-out", "somewhere"]);
    assert_eq!(output.status.code(), Some(USAGE_ERROR));
}

#[test]
fn help_documents_every_share_flag_and_hides_the_benchmark_override() {
    let home = tempfile::tempdir().unwrap();
    let output = netspeed(home.path(), &["--help"]);
    let help = String::from_utf8_lossy(&output.stdout);
    for flag in [
        "--share",
        "--share-endpoint",
        "--share-out",
        "--share-anonymize",
        "--share-sign-key",
        "--methodology",
    ] {
        assert!(help.contains(flag), "--help is missing {flag}");
    }
    assert!(
        help.contains("--share=local"),
        "help must show the local mode"
    );
    assert!(
        !help.contains("--server-url"),
        "--server-url must stay hidden"
    );
}

fn bench_server_binary() -> Option<PathBuf> {
    // <target>/<profile>/deps/<this test> -> <target>/<profile>/examples/bench_server
    let exe = std::env::current_exe().ok()?;
    let profile_dir = exe.parent()?.parent()?;
    let candidate = profile_dir
        .join("examples")
        .join(format!("bench_server{}", std::env::consts::EXE_SUFFIX));
    candidate.exists().then_some(candidate)
}

struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start_bench_server() -> Option<(Server, String)> {
    let binary = bench_server_binary()?;
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .ok()?
        .local_addr()
        .ok()?
        .port();
    let addr = format!("127.0.0.1:{port}");
    let child = Command::new(binary)
        .arg(&addr)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let server = Server(child);
    for _ in 0..100 {
        if std::net::TcpStream::connect(&addr).is_ok() {
            return Some((server, format!("http://{addr}")));
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    None
}

#[test]
#[ignore = "requires local socket binding"]
fn share_local_end_to_end_against_the_bench_server() {
    let Some((_server, url)) = start_bench_server() else {
        panic!("bench_server example is not built; run `cargo build --examples`");
    };
    let home = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let common = [
        "--server-url",
        url.as_str(),
        "--duration",
        "1s",
        "--no-history",
        "--no-live-ui",
        "--format",
        "json",
    ];

    // Without --share: no report is written and the JSON carries the version.
    let plain = netspeed(home.path(), &common);
    assert_eq!(plain.status.code(), Some(0), "{}", stderr(&plain));
    let json: serde_json::Value = serde_json::from_slice(&plain.stdout).unwrap();
    assert_eq!(
        json["methodology_version"],
        netspeed_cli::methodology::METHODOLOGY_VERSION
    );
    assert!(!stderr(&plain).contains("Local report"));

    // With --share=local: a report with a verifiable hash, stdout still pure JSON.
    let mut args = common.to_vec();
    args.extend(["--share=local", "--share-out", out.path().to_str().unwrap()]);
    let shared = netspeed(home.path(), &args);
    assert_eq!(shared.status.code(), Some(0), "{}", stderr(&shared));
    assert!(serde_json::from_slice::<serde_json::Value>(&shared.stdout).is_ok());
    assert!(stderr(&shared).contains("Local report written to"));

    let report = std::fs::read_dir(out.path())
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|e| e == "html"))
        .expect("an html report");
    let html = std::fs::read_to_string(report).unwrap();
    let marker = "id=\"netspeed-result\">";
    let start = html.find(marker).unwrap() + marker.len();
    let end = html[start..].find("</script>").unwrap() + start;
    let hash = netspeed_cli::share::canonical::sha256_hex(&html.as_bytes()[start..end]);
    assert!(
        html.contains(&hash),
        "embedded payload must hash to the shown hash"
    );
}
