//! Binary-level tests for `--methodology` and `--share`.
//!
//! None of these tests need the network.

use std::path::Path;
use std::process::{Command, Output};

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
    assert!(text.contains("docs/METHODOLOGY.md"));
    assert!(text.contains("methodology_version"));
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
    for flag in ["--share-anonymize"] {
        let output = netspeed(home.path(), &[flag]);
        assert_eq!(output.status.code(), Some(USAGE_ERROR), "{flag}");
    }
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
