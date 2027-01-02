// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! One entry point from parsed flags and a config file to a [`Config`].
//!
//! [`resolve`] applies `CLI flags > config file > built-in defaults`, validates the result
//! and returns every message instead of printing it.

use std::path::PathBuf;

use super::validate::{
    LoadedFile, read_config_file, read_config_file_at, validate_config, validate_tls_version_config,
};
use super::{Config, File, ValidationResult};
use crate::cli::{Args, TransportType};
use crate::error::Error;
use crate::profiles::UserProfile;

/// Where [`resolve`] looks for the config file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigFile {
    /// The user's config directory. A missing file is not a problem.
    Standard,
    /// This path. A missing file is reported as an error message.
    At(PathBuf),
    /// Use no config file, as library runs do.
    Ignored,
}

/// A configuration that may be used.
#[derive(Debug, Clone)]
pub struct Resolved {
    pub config: Config,
    /// Messages to show the user. Errors here did not stop the run: each invalid value fell
    /// back to its default because strict mode is off.
    pub report: ValidationResult,
}

/// Settings that must not be used, and why.
#[derive(Debug)]
pub struct Rejected {
    pub error: Error,
    /// Messages to show the user before the error.
    pub report: ValidationResult,
    /// What the settings resolved to, only for presenting the error in the chosen format.
    pub config: Config,
}

/// Resolve the configuration for a run.
///
/// # Errors
///
/// Fails if strict mode is on and any value is invalid. Strict or not, fails if a TLS setting
/// in the config file is invalid or is lost because the file does not parse, if the file exists
/// but cannot be read, if the server or Probe URL is invalid, or if `--source` or `--probe-url`
/// is combined with a protocol other than HTTP.
///
/// # Example
///
/// ```
/// use clap::Parser;
/// use netspeed_cli::cli::Args;
/// use netspeed_cli::config::{ConfigFile, resolve};
///
/// let args = Args::parse_from(["netspeed-cli", "--timeout", "30"]);
/// let resolved = resolve(&args, &ConfigFile::Ignored).unwrap();
/// assert_eq!(resolved.config.timeout(), 30);
/// assert!(resolved.report.valid);
/// ```
pub fn resolve(args: &Args, file: &ConfigFile) -> Result<Resolved, Box<Rejected>> {
    let LoadedFile {
        file,
        report,
        tls_setting_lost,
    } = match file {
        ConfigFile::Standard => read_config_file(),
        ConfigFile::At(path) => read_config_file_at(path),
        ConfigFile::Ignored => File::default().into(),
    };
    let config = Config::merge(args, &file);
    let report = with_profile_flag_warning(report.merge(validate_config(&file)), args);

    let checked = if tls_setting_lost {
        Err(Error::context(
            "Cannot apply the TLS settings that the config file may contain; refusing to continue without them",
        ))
    } else if config.strict() && !report.valid {
        Err(Error::context("Configuration validation failed"))
    } else {
        check_option_rules(&config).and_then(|()| check_interactive_rules(args))
    };
    match checked {
        Ok(()) => Ok(Resolved {
            report: with_tls_warnings(report, &config),
            config,
        }),
        Err(error) => Err(Box::new(Rejected {
            error,
            report,
            config,
        })),
    }
}

/// Add a warning if `--profile` names no known profile.
fn with_profile_flag_warning(report: ValidationResult, args: &Args) -> ValidationResult {
    match &args.profile {
        Some(name) if UserProfile::validate(name).is_err() => report.with_warning(format!(
            "Unknown profile '{name}'. Valid options: {}. Using '{}'.",
            UserProfile::VALID_NAMES.join(", "),
            UserProfile::default().name()
        )),
        _ => report,
    }
}

/// Refuse values that are invalid, or that cannot be used together.
fn check_option_rules(config: &Config) -> Result<(), Error> {
    let http = config.protocol() == TransportType::Http;

    // The raw TCP transport connects without binding a source address, so
    // `--source` would be silently ignored. Refuse instead of measuring the
    // wrong interface.
    if config.source().is_some() && !http {
        return Err(Error::context(
            "--source is only supported with --protocol http; the raw TCP transport cannot bind a source address",
        ));
    }
    if let Some(url) = config.server_url() {
        crate::servers::server_from_url(url)?;
    }
    if let Some(url) = config.probe_url() {
        crate::probe::normalize_url(url)?;
        // The Probe serves HTTP only; refuse instead of silently measuring another path.
        if !http {
            return Err(Error::context(
                "--probe-url is only supported with --protocol http (the default)",
            ));
        }
    }
    Ok(())
}

/// Refuse `--interactive` combined, on the command line, with a flag it cannot work
/// with. A value that came only from the config file (for example its `format` key) is
/// ignored instead of refused — `config` already merged the two and cannot tell them
/// apart, so this reads `args` directly.
#[allow(deprecated)]
fn check_interactive_rules(args: &Args) -> Result<(), Error> {
    if !args.interactive {
        return Ok(());
    }
    let mut conflicts = Vec::new();
    if args.quiet == Some(true) {
        conflicts.push("--quiet");
    }
    if args.list {
        conflicts.push("--list");
    }
    if args.history {
        conflicts.push("--history");
    }
    if args.share.is_some() {
        conflicts.push("--share");
    }
    if args.format.is_some() {
        conflicts.push("--format");
    }
    if args.json == Some(true) {
        conflicts.push("--json");
    }
    if args.csv == Some(true) {
        conflicts.push("--csv");
    }
    if args.simple == Some(true) {
        conflicts.push("--simple");
    }
    if conflicts.is_empty() {
        Ok(())
    } else {
        Err(Error::context(format!(
            "--interactive cannot be combined with {}",
            conflicts.join(", ")
        )))
    }
}

/// Add warnings about TLS settings that are usable but may surprise.
fn with_tls_warnings(mut report: ValidationResult, config: &Config) -> ValidationResult {
    if let Some(version) = config.tls_version() {
        if validate_tls_version_config(version).is_err() {
            report =
                report.with_warning(format!("Unknown TLS version '{version}', using defaults"));
        }
    }
    if config.pin_certs() && config.ca_cert().is_some() {
        report = report.with_warning(
            "Both --ca-cert and --restrict-tls-domains (--pin-certs alias) are set. Custom CA verification will be used before the speedtest.net domain restriction.",
        );
    }
    report
}

#[cfg(test)]
mod interactive_rule_tests {
    use super::*;
    use clap::Parser as _;

    fn args(flags: &[&str]) -> Args {
        Args::parse_from([&["netspeed-cli"], flags].concat())
    }

    #[test]
    fn interactive_alone_is_accepted() {
        assert!(check_interactive_rules(&args(&["--interactive"])).is_ok());
        assert!(check_interactive_rules(&args(&[])).is_ok());
    }

    #[test]
    fn interactive_refuses_quiet_list_history_share_and_machine_formats() {
        for flags in [
            &["--interactive", "--quiet"][..],
            &["--interactive", "--list"][..],
            &["--interactive", "--history"][..],
            &["--interactive", "--share"][..],
            &["--interactive", "--format", "json"][..],
            &["--interactive", "--json"][..],
            &["--interactive", "--csv"][..],
            &["--interactive", "--simple"][..],
        ] {
            let error = check_interactive_rules(&args(flags))
                .err()
                .unwrap_or_else(|| panic!("{flags:?} must be refused"));
            assert!(
                error.to_string().contains("--interactive"),
                "{flags:?}: {error}"
            );
            assert!(
                crate::bin_errors::is_config_error(&error),
                "{flags:?} must be a configuration error: {error}"
            );
        }
    }

    #[test]
    fn resolve_accepts_interactive_with_a_config_file_format() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "format = \"json\"\n").unwrap();
        let resolved = resolve(&args(&["--interactive"]), &ConfigFile::At(path))
            .expect("a config-file-only format must not be refused");
        // The merged config still carries it; only the interactive render path (in the
        // orchestrator) is responsible for not using it.
        assert_eq!(resolved.config.format(), Some(crate::config::Format::Json));
    }

    #[test]
    fn interactive_rules_never_look_at_the_config_file() {
        // The function takes only `args`, so a config-file-only format (merged into
        // `Config` before this check would ever see it) cannot trip this rule — proving
        // "a format set only in the config file is ignored" needs no file fixture here.
        let interactive_only = args(&["--interactive"]);
        assert!(interactive_only.format.is_none());
        assert!(check_interactive_rules(&interactive_only).is_ok());
    }
}
