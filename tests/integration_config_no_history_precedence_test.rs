// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Integration test for `no_history` precedence through the public entry point.
//!
//! Deleted from this file (previously testing `ConfigSource`/`Config::from_source`
//! directly, which only checked that `ConfigSource` fields were copied onto `Config`):
//! - `test_config_from_default_source`, `test_config_from_source_only_output`,
//!   `test_config_from_source_only_network`, `test_config_from_source_only_test_selection`,
//!   `test_config_from_source_only_servers`, `test_config_from_source_fully_custom`,
//!   `test_config_from_source_all_format_variants` — field-copying tests; the same
//!   defaults and CLI/file precedence are exercised through the real entry point by
//!   `src/config/tests.rs`'s "Precedence: real flags + TOML" suite.
//! - `test_sub_sources_can_be_built_independently`, `test_config_source_composes_sub_sources`
//!   — pure struct-construction/compile checks with no behavior to verify.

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
