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
        check_option_rules(&config)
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
