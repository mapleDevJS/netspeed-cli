// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
// Callers decide what to show, so this code returns warnings and errors instead of printing.
#![deny(clippy::print_stdout, clippy::print_stderr)]

use crate::cli::Args;
use crate::theme::Theme;
use serde::Deserialize;
use std::path::PathBuf;

pub mod output;
mod resolve;
pub mod share;
pub mod validate;

pub use output::{Format, OutputConfig};
pub use resolve::{ConfigFile, Rejected, Resolved, resolve};
pub use share::ShareConfig;
pub use validate::{ValidationResult, get_config_path_internal};

/// Request timeout when neither `--timeout` nor the config file sets one.
const DEFAULT_TIMEOUT_SECS: u64 = 10;

/// Whether an on/off setting is on: the flag wins, then the file, and off is the default.
fn enabled(flag: Option<bool>, file: Option<bool>) -> bool {
    flag.or(file).unwrap_or(false)
}

// ============================================================================
// Semantic config sub-structs (SRP: each struct has single responsibility)
// ============================================================================

/// Test execution configuration.
/// Controls which tests run and how (single vs multi-stream).
///
/// Named `TestSelection` to avoid collision with [`crate::test_config::TestConfig`]
/// which controls bandwidth measurement parameters (rounds, streams, payloads).
#[derive(Debug, Clone, Default)]
pub struct TestSelection {
    /// Do not perform download test
    pub no_download: bool,
    /// Do not perform upload test
    pub no_upload: bool,
    /// Use single connection instead of multiple
    pub single: bool,
}

impl TestSelection {
    /// Merge flags with the config file.
    fn merge(args: &Args, file: &File) -> Self {
        Self {
            no_download: enabled(args.no_download, file.no_download),
            no_upload: enabled(args.no_upload, file.no_upload),
            single: enabled(args.single, file.single),
        }
    }
}

/// Network and transport configuration.
/// Controls connection behavior, timeouts, and TLS settings.
#[derive(Debug, Clone)]
pub struct NetworkConfig {
    /// Source IP address to bind to
    pub source: Option<String>,
    /// HTTP timeout in seconds: per request, or per wait for data in the download test
    pub timeout: u64,
    /// Path to custom CA certificate for TLS
    pub ca_cert: Option<String>,
    /// Minimum TLS version (1.2 or 1.3)
    pub tls_version: Option<String>,
    /// Restrict TLS connections to speedtest.net and ookla.com domains.
    pub pin_certs: bool,
    /// Transport protocol for data transfer (http, raw, auto)
    pub protocol: crate::cli::TransportType,
    /// Run each measurement phase for a fixed duration
    pub duration: Option<std::time::Duration>,
    /// Remove the byte cap entirely
    pub unlimited_bytes: bool,
    /// Measure this server instead of discovering one (benchmarks and tests)
    pub server_url: Option<String>,
    /// Measure a self-hosted Netspeed Probe instead of speedtest.net
    pub probe_url: Option<String>,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            source: None,
            timeout: DEFAULT_TIMEOUT_SECS,
            ca_cert: None,
            tls_version: None,
            pin_certs: false,
            protocol: crate::cli::TransportType::Http,
            duration: None,
            unlimited_bytes: false,
            server_url: None,
            probe_url: None,
        }
    }
}

impl NetworkConfig {
    /// Merge flags with the config file.
    fn merge(args: &Args, file: &File) -> Self {
        Self {
            source: args.source.clone(),
            timeout: args
                .timeout
                .or(file.timeout)
                .unwrap_or(DEFAULT_TIMEOUT_SECS),
            ca_cert: args.ca_cert.clone().or_else(|| file.ca_cert.clone()),
            tls_version: args.tls_version.clone().or_else(|| {
                file.tls_version
                    .clone()
                    .filter(|v| validate::validate_tls_version_config(v).is_ok())
            }),
            pin_certs: enabled(args.pin_certs, file.pin_certs),
            protocol: args.protocol.or(file.protocol).unwrap_or_default(),
            duration: args.duration.or(file.duration),
            unlimited_bytes: enabled(args.unlimited_bytes, file.unlimited_bytes),
            server_url: args.server_url.clone(),
            probe_url: args.probe_url.clone(),
        }
    }
}

/// Server selection configuration.
/// Controls which speedtest.net servers are used.
#[derive(Debug, Clone, Default)]
pub struct ServerSelection {
    /// Specific server IDs to use (empty = auto-select)
    pub server_ids: Vec<String>,
    /// Server IDs to exclude from selection
    pub exclude_ids: Vec<String>,
}

// ============================================================================
// Main Config struct (composition of sub-structs)
// ============================================================================

#[derive(Debug, Default, Clone, Deserialize)]
pub struct File {
    pub no_history: Option<bool>,
    pub no_download: Option<bool>,
    pub no_upload: Option<bool>,
    pub single: Option<bool>,
    pub bytes: Option<bool>,
    pub simple: Option<bool>,
    pub csv: Option<bool>,
    pub csv_delimiter: Option<char>,
    pub csv_header: Option<bool>,
    pub json: Option<bool>,
    /// Output format, with the same names as `--format`.
    #[serde(default, deserialize_with = "de_format")]
    pub format: Option<Format>,
    /// Suppress all progress output.
    pub quiet: Option<bool>,
    /// Disable emoji output.
    pub no_emoji: Option<bool>,
    pub timeout: Option<u64>,
    pub profile: Option<String>,
    pub theme: Option<String>,
    /// Custom user agent string (optional, defaults to browser-like UA).
    pub custom_user_agent: Option<String>,
    /// Enable strict config mode - invalid values cause warnings.
    pub strict: Option<bool>,
    /// Path to a custom CA certificate file for TLS verification.
    pub ca_cert: Option<String>,
    /// Minimum TLS version (1.2 or 1.3).
    pub tls_version: Option<String>,
    /// Restrict TLS connections to speedtest.net and ookla.com domains.
    pub pin_certs: Option<bool>,
    /// Transport protocol for data transfer (http, raw, auto).
    #[serde(default, deserialize_with = "de_transport_type")]
    pub protocol: Option<crate::cli::TransportType>,
    /// Duration for each measurement phase (e.g., "30s").
    #[serde(default, deserialize_with = "de_duration")]
    pub duration: Option<std::time::Duration>,
    /// Remove the byte cap entirely.
    pub unlimited_bytes: Option<bool>,
    /// Base URL of the result service used by `--share`.
    pub share_endpoint: Option<String>,
    /// Path to an Ed25519 PKCS#8 PEM key used to sign shared results.
    pub share_sign_key: Option<String>,
    /// Redact IP, ISP, location and server host from shared results.
    pub share_anonymize: Option<bool>,
}

/// Deserialize an optional phase duration (`"30s"`, `"2m"`, …) from a
/// config file string using the same parser as `--duration`.
fn de_duration<'de, D>(deserializer: D) -> Result<Option<std::time::Duration>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::Deserialize as _;
    let value = Option::<String>::deserialize(deserializer)?;
    value
        .map(|s| {
            crate::cli::parse_duration_value(&s)
                .map_err(|e| serde::de::Error::custom(format!("invalid duration '{s}': {e}")))
        })
        .transpose()
}

/// Deserialize a `--format` value from a config file string.
fn de_format<'de, D>(deserializer: D) -> Result<Option<Format>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use clap::ValueEnum as _;
    use serde::Deserialize as _;
    let value = Option::<String>::deserialize(deserializer)?;
    value
        .map(|s| {
            crate::cli::OutputFormatType::from_str(&s, true)
                .map(Format::from_cli_type)
                .map_err(|_| {
                    let names: Vec<String> = crate::cli::OutputFormatType::value_variants()
                        .iter()
                        .filter_map(|v| Some(v.to_possible_value()?.get_name().to_string()))
                        .collect();
                    serde::de::Error::custom(format!(
                        "invalid format '{s}': expected one of {}",
                        names.join(", ")
                    ))
                })
        })
        .transpose()
}

/// Deserialize a `--protocol` value (`http`, `raw`/`tcp`, `auto`) from a
/// config file string. `TransportType` only derives clap's `ValueEnum`
/// (it is included by `build.rs`), so TOML values are parsed here.
fn de_transport_type<'de, D>(deserializer: D) -> Result<Option<crate::cli::TransportType>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::Deserialize as _;
    let value = Option::<String>::deserialize(deserializer)?;
    value
        .map(|s| match s.to_ascii_lowercase().as_str() {
            "http" => Ok(crate::cli::TransportType::Http),
            "raw" | "tcp" => Ok(crate::cli::TransportType::Raw),
            "auto" => Ok(crate::cli::TransportType::Auto),
            other => Err(serde::de::Error::custom(format!(
                "invalid protocol '{other}': expected http, raw, tcp, or auto"
            ))),
        })
        .transpose()
}

/// Main configuration struct composed of semantic sub-structs.
///
/// Groups related configuration into cohesive units for better code organization:
/// - `OutputConfig` — output and display settings
/// - `TestSelection` — test execution controls
/// - `NetworkConfig` — network and TLS settings
/// - `ServerSelection` — server filtering options

#[derive(Debug, Clone, Default)]
pub struct Config {
    /// Output and display configuration
    pub output: OutputConfig,
    /// Test execution controls
    pub test: TestSelection,
    /// Network and transport configuration
    pub network: NetworkConfig,
    /// Server selection criteria
    pub servers: ServerSelection,
    /// Result sharing (`--share`)
    pub share: ShareConfig,
    /// Custom user agent (file config only, not CLI)
    pub custom_user_agent: Option<String>,
    /// Strict validation mode
    pub strict: bool,
}

// ConfigProvider trait exposing read‑only config
pub trait ConfigProvider: Send + Sync {
    fn config(&self) -> &Config;
}

impl ConfigProvider for Config {
    fn config(&self) -> &Config {
        self
    }
}

impl Config {
    /// Merge flags with the config file: flags win, then the file, then the defaults.
    fn merge(args: &Args, file: &File) -> Self {
        Self {
            output: OutputConfig::merge(args, file),
            test: TestSelection::merge(args, file),
            network: NetworkConfig::merge(args, file),
            servers: ServerSelection {
                server_ids: args.server.clone(),
                exclude_ids: args.exclude.clone(),
            },
            share: ShareConfig::merge(args, file),
            custom_user_agent: file.custom_user_agent.clone(),
            strict: enabled(args.strict_config, file.strict),
        }
    }

    /// Whether test results should be saved to history.
    ///
    /// Machine-readable formats (JSON, JSONL, CSV) corrupt stdout when
    /// mixed with history output, so we skip saving in those cases.
    ///
    /// # Example
    ///
    /// ```
    /// use netspeed_cli::config::Config;
    ///
    /// let config = Config::default();
    /// // Default format is Detailed → should save history
    /// assert!(config.should_save_history());
    /// ```
    #[must_use]
    pub fn should_save_history(&self) -> bool {
        if self.output.no_history {
            return false;
        }
        // Machine-readable formats corrupt stdout
        if self.format().is_some_and(|f| f.is_machine_readable()) {
            return false;
        }
        // Legacy format flags also skip history
        if self.json() || self.csv() {
            return false;
        }
        true
    }

    // ========================================================================
    // Output getters (delegates to output sub-struct)
    // ========================================================================

    // ========================================================================
    // Test execution getters (delegates to test sub-struct)
    // ========================================================================

    /// Whether to skip download test.
    #[must_use]
    pub fn no_download(&self) -> bool {
        self.test.no_download
    }

    /// Whether to skip upload test.
    #[must_use]
    pub fn no_upload(&self) -> bool {
        self.test.no_upload
    }

    /// Whether to use single connection mode.
    #[must_use]
    pub fn single(&self) -> bool {
        self.test.single
    }

    /// Whether to display values in bytes instead of bits.
    #[must_use]
    pub fn bytes(&self) -> bool {
        self.output.bytes
    }

    /// Whether to use simple output format.
    #[must_use]
    pub fn simple(&self) -> bool {
        self.output.simple
    }

    /// Whether to output in CSV format.
    #[must_use]
    pub fn csv(&self) -> bool {
        self.output.csv
    }

    /// Whether to output in JSON format.
    #[must_use]
    pub fn json(&self) -> bool {
        self.output.json
    }

    /// Whether to suppress all progress output.
    #[must_use]
    pub fn quiet(&self) -> bool {
        self.output.quiet
    }

    /// Whether to display server list and exit.
    #[must_use]
    pub fn list(&self) -> bool {
        self.output.list
    }

    /// Whether to use minimal ASCII-only output.
    #[must_use]
    pub fn minimal(&self) -> bool {
        self.output.minimal
    }

    /// The color theme for terminal output.
    #[must_use]
    pub fn theme(&self) -> Theme {
        self.output.theme
    }

    /// The CSV field delimiter.
    #[must_use]
    pub fn csv_delimiter(&self) -> char {
        self.output.csv_delimiter
    }

    /// Whether to include CSV headers.
    #[must_use]
    pub fn csv_header(&self) -> bool {
        self.output.csv_header
    }

    /// The user profile for customized output.
    #[must_use]
    pub fn profile(&self) -> Option<&str> {
        self.output.profile.as_deref()
    }

    /// The output format (supersedes legacy --json/--csv/--simple).
    #[must_use]
    pub fn format(&self) -> Option<Format> {
        self.output.format.or({
            if self.output.json {
                Some(Format::Json)
            } else if self.output.csv {
                Some(Format::Csv)
            } else if self.output.simple {
                Some(Format::Simple)
            } else {
                None
            }
        })
    }

    // ========================================================================
    // Network getters (delegates to network sub-struct)
    // ========================================================================

    /// The HTTP request timeout in seconds.
    #[must_use]
    pub fn timeout(&self) -> u64 {
        self.network.timeout
    }

    /// The source IP address to bind to.
    #[must_use]
    pub fn source(&self) -> Option<&str> {
        self.network.source.as_deref()
    }

    /// Path to custom CA certificate for TLS.
    #[must_use]
    pub fn ca_cert(&self) -> Option<&str> {
        self.network.ca_cert.as_deref()
    }

    /// Path to custom CA certificate as [`PathBuf`] (avoids double-allocation).
    ///
    /// Internal-only: external consumers should use [`ca_cert()`] which returns `Option<&str>`.
    #[must_use]
    pub(crate) fn ca_cert_path(&self) -> Option<PathBuf> {
        self.network.ca_cert.as_ref().map(PathBuf::from)
    }

    /// Minimum TLS version (1.2 or 1.3).
    #[must_use]
    pub fn tls_version(&self) -> Option<&str> {
        self.network.tls_version.as_deref()
    }

    /// Whether speedtest.net/ookla.com TLS domain restriction is enabled.
    #[must_use]
    pub fn pin_certs(&self) -> bool {
        self.network.pin_certs
    }

    /// Explicit server URL that replaces server discovery (benchmarks and tests).
    #[must_use]
    pub fn server_url(&self) -> Option<&str> {
        self.network.server_url.as_deref()
    }

    /// Self-hosted Netspeed Probe selected with `--probe-url`, if any.
    #[must_use]
    pub fn probe_url(&self) -> Option<&str> {
        self.network.probe_url.as_deref()
    }

    /// Result sharing settings (`--share`).
    #[must_use]
    pub fn share(&self) -> &ShareConfig {
        &self.share
    }

    /// Transport protocol for data transfer.
    #[must_use]
    pub fn protocol(&self) -> crate::cli::TransportType {
        self.network.protocol
    }

    /// Duration for each measurement phase (overrides byte cap).
    #[must_use]
    pub fn duration(&self) -> Option<std::time::Duration> {
        self.network.duration
    }

    /// Whether byte cap is removed entirely.
    #[must_use]
    pub fn unlimited_bytes(&self) -> bool {
        self.network.unlimited_bytes
    }

    /// Measurement termination policy implied by `--duration`/`--unlimited-bytes`.
    ///
    /// `--duration` takes precedence (a fixed-duration phase is inherently
    /// uncapped); otherwise `--unlimited-bytes`, otherwise the default
    /// 256 MiB byte cap.
    #[must_use]
    pub fn termination_policy(&self) -> crate::transport::TerminationPolicy {
        if let Some(duration) = self.network.duration {
            crate::transport::TerminationPolicy::Duration(duration)
        } else if self.network.unlimited_bytes {
            crate::transport::TerminationPolicy::Unlimited
        } else {
            crate::transport::TerminationPolicy::MaxBytes(
                crate::transport::DEFAULT_MEASUREMENT_BYTES,
            )
        }
    }

    // ========================================================================
    // Server selection getters (delegates to servers sub-struct)
    // ========================================================================

    /// Specific server IDs to use (empty = auto-select).
    #[must_use]
    pub fn server_ids(&self) -> &[String] {
        &self.servers.server_ids
    }

    /// Server IDs to exclude from selection.
    #[must_use]
    pub fn exclude_ids(&self) -> &[String] {
        &self.servers.exclude_ids
    }

    // ========================================================================
    // Top-level getters
    // ========================================================================

    /// Custom user agent string (file config only).
    #[must_use]
    pub fn custom_user_agent(&self) -> Option<&str> {
        self.custom_user_agent.as_deref()
    }

    /// Whether strict validation mode is enabled.
    #[must_use]
    pub fn strict(&self) -> bool {
        self.strict
    }
}

#[cfg(test)]
mod tests;
