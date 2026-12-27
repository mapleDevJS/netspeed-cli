// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Which config file values are refused, and what strict mode changes, through the public
//! entry point.

use clap::Parser as _;
use netspeed_cli::cli::Args;
use netspeed_cli::config::{ConfigFile, Rejected, Resolved, ValidationResult, resolve};

fn resolve_file(flags: &[&str], toml: &str) -> Result<Resolved, Box<Rejected>> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, toml).unwrap();
    let args = Args::parse_from([&["netspeed-cli"], flags].concat());
    resolve(&args, &ConfigFile::At(path))
}

/// The messages of a run that may continue.
fn accepted(flags: &[&str], toml: &str) -> ValidationResult {
    match resolve_file(flags, toml) {
        Ok(resolved) => resolved.report,
        Err(rejected) => panic!("{toml}: {}", rejected.error),
    }
}

const INVALID: [(&str, &str); 3] = [
    ("profile = \"bad_profile\"", "bad_profile"),
    ("theme = \"neon\"", "neon"),
    ("csv_delimiter = \"X\"", "Invalid CSV delimiter 'X'"),
];

#[test]
fn an_invalid_value_is_reported_but_stops_only_strict_runs() {
    for (toml, expected) in INVALID {
        let report = accepted(&[], toml);
        assert!(!report.valid, "{toml}");
        assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
        assert!(report.errors[0].contains(expected), "{:?}", report.errors);

        let rejected = resolve_file(&["--strict-config"], toml).unwrap_err();
        assert_eq!(rejected.report.errors, report.errors);
    }
}

#[test]
fn strict_mode_can_be_set_in_the_file_and_the_flag_overrides_it() {
    let strict = "strict = true\nprofile = \"bad\"";
    let lenient = "strict = false\nprofile = \"bad\"";
    assert!(resolve_file(&[], strict).is_err());
    assert!(resolve_file(&["--strict-config=false"], strict).is_ok());
    assert!(resolve_file(&[], lenient).is_ok());
    assert!(resolve_file(&["--strict-config"], lenient).is_err());
}

#[test]
fn every_problem_in_the_file_is_reported() {
    let toml = INVALID.map(|(line, _)| line).join("\n") + "\nsimple = true";
    let report = accepted(&[], &toml);
    assert_eq!(report.errors.len(), 3, "{:?}", report.errors);
    for (_, expected) in INVALID {
        assert!(report.errors.iter().any(|e| e.contains(expected)));
    }
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
}

#[test]
fn deprecated_keys_warn_and_never_stop_a_strict_run() {
    for key in ["simple", "csv", "json"] {
        let report = accepted(&["--strict-config"], &format!("{key} = true"));
        assert!(report.valid);
        assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
        assert!(report.warnings[0].contains(&format!("'{key}' option is deprecated")));
    }
}

#[test]
fn every_documented_value_is_accepted_without_a_message() {
    let themes = ["dark", "light", "high-contrast", "monochrome"].map(|v| ("theme", v));
    let profiles =
        ["gamer", "streamer", "remote-worker", "power-user", "casual"].map(|v| ("profile", v));
    let delimiters = [",", ";", "|", "\\t"].map(|v| ("csv_delimiter", v));
    let empty = String::new();
    let files = themes
        .iter()
        .chain(&profiles)
        .chain(&delimiters)
        .map(|(key, value)| format!("{key} = \"{value}\""));
    for toml in files.chain([empty]) {
        let report = accepted(&["--strict-config"], &toml);
        assert!(
            report.valid && report.warnings.is_empty(),
            "{toml}: {report:?}"
        );
    }
}
