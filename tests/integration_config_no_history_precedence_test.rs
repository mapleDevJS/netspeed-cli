// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Integration test for `no_history` precedence through the public entry point.

use clap::Parser as _;
use netspeed_cli::cli::Args;
use netspeed_cli::config::{ConfigFile, resolve};

fn should_save_history(flags: &[&str], toml: &str) -> bool {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, toml).unwrap();
    let args = Args::parse_from([&["netspeed-cli"], flags].concat());
    resolve(&args, &ConfigFile::At(path))
        .unwrap()
        .config
        .should_save_history()
}

#[test]
fn no_history_respects_cli_and_file_precedence() {
    // No CLI override: the file's `no_history = true` wins.
    assert!(!should_save_history(&[], "no_history = true"));

    // CLI explicitly turns history back on, overriding the file.
    assert!(should_save_history(
        &["--no-history=false"],
        "no_history = true"
    ));

    // CLI explicitly disables history, overriding the file.
    assert!(!should_save_history(
        &["--no-history"],
        "no_history = false"
    ));

    // A machine-readable format skips history regardless of `no_history`.
    assert!(!should_save_history(
        &["--no-history=false", "--format=json"],
        "no_history = true"
    ));
}
