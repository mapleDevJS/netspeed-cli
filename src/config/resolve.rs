// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! One entry point from parsed flags and a config file to a [`Config`].
//!
//! [`resolve`] applies `CLI flags > config file > built-in defaults`, validates the result
//! and returns every message instead of printing it.

use std::path::PathBuf;

use super::validate::{LoadedFile, read_config_file, read_config_file_at};
use super::{Config, ConfigSource, File, ValidationResult};
use crate::error::Error;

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
/// Fails if strict mode is on and any value is invalid, or if a TLS setting in the config
/// file is invalid, strict or not.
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
pub fn resolve(args: &crate::cli::Args, file: &ConfigFile) -> Result<Resolved, Box<Rejected>> {
    let loaded = match file {
        ConfigFile::Standard => read_config_file(),
        ConfigFile::At(path) => read_config_file_at(path),
        ConfigFile::Ignored => File::default().into(),
    };
    resolve_loaded(args, loaded)
}

/// [`resolve`] for a file that was already read.
pub(crate) fn resolve_loaded(
    args: &crate::cli::Args,
    loaded: LoadedFile,
) -> Result<Resolved, Box<Rejected>> {
    let LoadedFile {
        file,
        report,
        invalid_tls_setting,
    } = loaded;
    let source = ConfigSource::from_args(args);
    let config = Config::from_source_with_file(&source, Some(file.clone()));
    let report = report.merge(config.validate_and_report(&source, Some(file)));

    let error = if invalid_tls_setting {
        "Invalid TLS setting in the config file; refusing to continue without it"
    } else if config.strict() && !report.valid {
        "Configuration validation failed"
    } else {
        return Ok(Resolved { config, report });
    };
    Err(Box::new(Rejected {
        error: Error::context(error),
        report,
        config,
    }))
}
