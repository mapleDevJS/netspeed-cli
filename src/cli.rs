// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
pub use clap::ArgAction;
use clap::{Parser, ValueEnum};

// Shared validation functions (also used by build.rs via include!)
include!("validate.rs");

/// Transport protocol type for data transfer.
#[derive(Clone, Copy, Debug, Default, ValueEnum, PartialEq, Eq)]
pub enum TransportType {
    /// Standard HTTP/HTTPS (default, compatible with all servers)
    #[value(name = "http")]
    #[default]
    Http,
    /// Raw TCP socket protocol on port 8080 (for gigabit+ testing)
    #[value(name = "raw", alias = "tcp")]
    Raw,
    /// Try raw first, fall back to HTTP with warning
    #[value(name = "auto")]
    Auto,
}

/// How `--share` publishes a result.
#[derive(Clone, Copy, Debug, Default, ValueEnum, PartialEq, Eq)]
pub enum ShareMode {
    /// Upload when an endpoint is configured; otherwise write a local report
    #[value(name = "auto")]
    #[default]
    Auto,
    /// Always write a self-contained HTML report with a content hash
    #[value(name = "local")]
    Local,
    /// Upload to the share endpoint and fail if that is not possible
    #[value(name = "url")]
    Url,
}

#[derive(Parser, Debug)]
#[allow(clippy::struct_excessive_bools)]
#[allow(deprecated)]
#[command(name = "netspeed-cli")]
#[command(version = env!("CARGO_PKG_VERSION"))]
#[command(
    about = "Test internet bandwidth via speedtest.net servers",
    long_about = "Test internet bandwidth via speedtest.net servers.

The default workflow runs a full bandwidth test:
  1. Discover nearest speedtest.net servers
  2. Measure latency (8 ping samples → latency, jitter, packet loss)
  3. Measure download speed (multi-stream, concurrent downloads)
  4. Measure upload speed (multi-stream, concurrent uploads)
  5. Grade results (A+ to F) and summarize them for the selected profile

Configuration precedence: CLI flags override config file values, which override built-in defaults.
Results are saved to a local history file for trend tracking."
)]
#[command(
    after_help = "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
Examples:
  netspeed-cli                           Card report (default)
  netspeed-cli --format compact          Quick summary with ratings
  netspeed-cli --format json             Machine-readable output
  netspeed-cli --profile gamer           Grade results for gaming priorities
  netspeed-cli --list                    List available servers
  netspeed-cli --history                 Show test history
  netspeed-cli --minimal                 Use ASCII/plain output
  netspeed-cli --no-live-ui              Suppress interactive progress rendering
  netspeed-cli --quiet                   Suppress progress output
  netspeed-cli --share=local             Also write a self-contained, hashed HTML report
  netspeed-cli --share --share-endpoint https://share.example
                                         Upload and print a permalink (self-hosted service)

Measurement methodology:
  Warm-up samples are excluded. Sustained speed is the median of interval samples
  after trimming the lowest 30% and highest 10%; fewer than 5 samples fall back
  to the median. A low-confidence warning marks measurements limited by the
  default byte cap. JSON/JSONL also include transport and termination reason.
  Every result carries `methodology_version`; run --methodology for the document.
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
)]
#[derive(Default)]
pub struct Args {
    /// Skip download test (bare switch enables; explicit true/false also accepted)
    #[arg(long, action = ArgAction::Set, default_missing_value = "true", num_args = 0..=1, long_help = "Skip the download test. Use --no-download to enable skipping; --no-download=false keeps the download test enabled.")]
    pub no_download: Option<bool>,

    /// Skip upload test (bare switch enables; explicit true/false also accepted)
    #[arg(long, action = ArgAction::Set, default_missing_value = "true", num_args = 0..=1, long_help = "Skip the upload test. Use --no-upload to enable skipping; --no-upload=false keeps the upload test enabled.")]
    pub no_upload: Option<bool>,

    /// Only use a single connection instead of multiple
    ///
    /// A single connection measures sustained throughput.
    /// The default uses multiple connections to measure burst/bandwidth capacity.
    #[arg(
        long,
        action = ArgAction::Set,
        default_missing_value = "true",
        num_args = 0..=1,
        long_help = "Use a single TCP connection for testing (measures sustained throughput).\nThe default uses multiple connections (measures burst/bandwidth capacity)."
    )]
    pub single: Option<bool>,

    /// Display values in bytes instead of bits
    ///
    /// The default displays values in bits (standard for ISP advertising).
    #[arg(
        long,
        action = ArgAction::Set,
        default_missing_value = "true",
        num_args = 0..=1,
        long_help = "Display values in bytes instead of bits per second.\nThe default uses bits (standard for ISP advertising)."
    )]
    pub bytes: Option<bool>,

    /// Suppress verbose output, only show basic information
    ///
    /// Basic information = one-line summary: latency, download, upload.
    #[deprecated(since = "0.9.0", note = "Use --format simple instead")]
    #[arg(
        long,
        action = ArgAction::Set,
        default_missing_value = "true",
        num_args = 0..=1,
        long_help = "Suppress verbose output, only show basic information.\nBasic information = one-line summary: latency, download, upload.\nDeprecated: use --format simple instead."
    )]
    pub simple: Option<bool>,

    /// Output in CSV format
    ///
    /// CSV output is suitable for spreadsheet analysis.
    /// Use --csv-header to include column names.
    #[deprecated(since = "0.9.0", note = "Use --format csv instead")]
    #[arg(
        long,
        action = ArgAction::Set,
        default_missing_value = "true",
        num_args = 0..=1,
        long_help = "Output in CSV format for spreadsheet analysis.\nDeprecated: use --format csv instead."
    )]
    pub csv: Option<bool>,

    /// Single character delimiter for CSV output [default: ,]
    #[arg(long, value_parser = validate_csv_delimiter)]
    pub csv_delimiter: Option<char>,

    /// Print CSV headers
    #[arg(long, action = ArgAction::Set, default_missing_value = "true", num_args = 0..=1)]
    pub csv_header: Option<bool>,

    /// Output in JSON format
    ///
    /// JSON output is machine-readable and includes all measured values.
    #[deprecated(since = "0.9.0", note = "Use --format json instead")]
    #[arg(
        long,
        action = ArgAction::Set,
        default_missing_value = "true",
        num_args = 0..=1,
        long_help = "Output in JSON format (machine-readable).\nDeprecated: use --format json instead."
    )]
    pub json: Option<bool>,

    /// Output format (supersedes --json, --csv, --simple)
    #[arg(long, value_enum)]
    pub format: Option<OutputFormatType>,

    /// Display a list of speedtest.net servers sorted by distance
    #[arg(
        long,
        long_help = "Display a list of nearby speedtest.net servers sorted by distance.\nDoes not run a bandwidth test."
    )]
    pub list: bool,

    /// Specify a server ID to test against (can be supplied multiple times)
    #[arg(long)]
    pub server: Vec<String>,

    /// Exclude a server from selection (can be supplied multiple times)
    #[arg(long)]
    pub exclude: Vec<String>,

    /// Source IP address to bind to (IPv4 or IPv6)
    #[arg(long, value_parser = validate_ip_address, long_help = "Source IP address to bind to (IPv4 or IPv6).\nUseful on multi-homed systems to select a specific interface.")]
    pub source: Option<String>,

    /// HTTP timeout in seconds [default: 10]
    #[arg(long, value_parser = validate_timeout, long_help = "HTTP timeout in seconds [default: 10]\nLimits each HTTP request, from connecting to the last byte. In the download test it limits only how long the server may send nothing, so it does not cut off a slow download that keeps receiving data.")]
    pub timeout: Option<u64>,

    /// Generate shell completion script
    #[arg(long, value_enum)]
    pub generate_completion: Option<ShellType>,

    /// Display test history
    #[arg(
        long,
        long_help = "Display test history from the local JSON file.\nDoes not run a bandwidth test."
    )]
    pub history: bool,

    /// Print the history file path and exit
    #[arg(long)]
    pub show_history_path: bool,

    /// Run without saving the result to history
    #[arg(long, action = ArgAction::Set, default_missing_value = "true", num_args = 0..=1)]
    pub no_history: Option<bool>,

    /// Suppress all progress output (JSON/CSV still go to stdout)
    #[arg(
        long,
        action = ArgAction::Set,
        default_missing_value = "true",
        num_args = 0..=1,
        long_help = "Suppress all progress output during the test.\nJSON/CSV output still goes to stdout."
    )]
    pub quiet: Option<bool>,

    /// Disable live progress rendering in interactive terminals
    #[arg(long)]
    pub no_live_ui: bool,

    /// Validate configuration and exit without running tests
    #[arg(
        long,
        long_help = "Validate configuration and exit without running tests.\nPrints the server that would be selected and confirms connectivity."
    )]
    pub dry_run: bool,

    /// Disable emoji output (for environments where emojis don't render well)
    #[arg(long, action = ArgAction::Set, default_missing_value = "true", num_args = 0..=1, long_help = "Disable emoji output (for environments where emojis don't render well).\nUse --no-emoji=false to override no_emoji in the config file.")]
    pub no_emoji: Option<bool>,

    /// Use ASCII/plain output; this is separate from --format minimal
    #[arg(long, action = ArgAction::Set, default_missing_value = "true", num_args = 0..=1, long_help = "Use ASCII/plain output without Unicode box-drawing characters. This is separate from --format minimal, which selects a terse grade-and-speeds format. Use --minimal=false to disable this setting.")]
    pub minimal: Option<bool>,

    /// User profile for grading results (gamer, streamer, remote-worker, power-user, casual) [default: casual]
    ///
    /// Profiles change grades and wording, not which sections are shown.
    /// gamer = latency-focused, streamer = download-focused, etc.
    #[arg(
        long,
        value_name = "PROFILE",
        long_help = "User profile for grading results.\nProfiles change grades and wording, not which sections are shown:\n  gamer:          Latency-focused (ping/jitter weighted higher)\n  streamer:       Download-focused (download weighted higher)\n  remote-worker:  Upload-focused (upload weighted higher)\n  power-user:     Balanced weights, strictest speed thresholds\n  casual:         Everyday use, relaxed thresholds (default)"
    )]
    pub profile: Option<String>,

    /// Output color theme (dark, light, high-contrast, monochrome) [default: dark]
    #[arg(long, value_name = "THEME")]
    pub theme: Option<String>,

    /// Show the configuration file path and exit
    #[arg(long)]
    pub show_config_path: bool,

    /// Print the measurement methodology version and document location, then exit
    #[arg(
        long,
        long_help = "Print the measurement methodology version and where to read it, then exit.\nEvery JSON, JSONL and CSV result carries the same version as `methodology_version`.\nDoes not run a bandwidth test."
    )]
    pub methodology: bool,

    /// Fail on invalid configuration (warnings remain nonfatal)
    #[arg(long, action = ArgAction::Set, default_missing_value = "true", num_args = 0..=1, long_help = "Enable strict configuration validation. Validation errors cause failure; warnings are reported and remain nonfatal. Use --strict-config=false to disable strict validation.")]
    pub strict_config: Option<bool>,

    /// Path to a custom CA certificate file (PEM/DER format)
    ///
    /// When specified, the client will use this certificate for TLS verification
    /// instead of the system default certificates.
    #[arg(long, value_name = "PATH", value_parser = validate_ca_cert_path, long_help = "Path to a custom CA certificate file (PEM/DER format).\nWhen specified, the client uses this certificate for TLS verification\ninstead of the system default certificates.")]
    pub ca_cert: Option<String>,

    /// Minimum TLS version to use (1.2 or 1.3)
    ///
    /// The default and minimum 1.2 allow both TLS 1.2 and 1.3.
    /// Minimum 1.3 disables TLS 1.2.
    #[arg(long, value_name = "VERSION", value_parser = validate_tls_version, long_help = "Minimum TLS version to use (1.2 or 1.3).\nThe default and minimum 1.2 allow both TLS 1.2 and 1.3.\nMinimum 1.3 disables TLS 1.2.")]
    pub tls_version: Option<String>,

    /// Restrict TLS connections to speedtest.net and ookla.com domains
    ///
    /// Normal rustls/webpki certificate-chain and hostname validation still run.
    /// This option adds a speedtest.net/ookla.com domain allowlist on top.
    #[arg(
        long = "restrict-tls-domains",
        visible_alias = "pin-certs",
        action = ArgAction::Set,
        default_missing_value = "true",
        num_args = 0..=1,
        long_help = "Restrict TLS connections to speedtest.net and ookla.com domains.\nThis is a domain allowlist, not certificate or public-key pinning. It only\napplies to TLS connections; plain HTTP is not restricted. Normal rustls/webpki\ncertificate-chain and hostname validation still run. The legacy --pin-certs\nflag remains available as an alias."
    )]
    pub pin_certs: Option<bool>,

    /// Transport protocol for data transfer
    ///
    /// http: Standard HTTP/HTTPS (default, compatible with all servers)
    /// raw:  Raw TCP socket protocol on port 8080 (for gigabit+ testing)
    /// auto: Try raw first, fall back to HTTP with warning
    ///
    /// [default: http]
    #[arg(long, value_enum)]
    pub protocol: Option<TransportType>,

    /// Run each measurement phase for a fixed duration (e.g., 10s, 30s, 60s)
    ///
    /// Overrides the default 256 MiB byte cap. Use for sustained throughput testing.
    /// The phase duration is capped at the 120 second safety limit.
    #[arg(long, value_name = "DURATION", value_parser = parse_duration_value)]
    pub duration: Option<std::time::Duration>,

    /// Share the result: permalink or self-contained report (auto, local, url)
    ///
    /// Nothing is uploaded or written unless this flag is given.
    #[arg(
        long,
        value_enum,
        value_name = "MODE",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "auto",
        long_help = "Share the result after the test. Nothing is uploaded or written unless this flag is given.\n\
  --share        Upload to the share endpoint and print a permalink. With no endpoint\n\
                 configured, write a local report instead and say so.\n\
  --share=local  Always write a self-contained HTML report (SHA-256 content hash,\n\
                 optional Ed25519 signature, verification instructions).\n\
  --share=url    Require a permalink; fail if no endpoint is configured or the upload fails.\n\
A notice lists exactly what is shared (metrics, server info, public IP, ISP). Use\n\
--share-anonymize to redact IP, ISP, location, server host and distance. The notice and the\n\
resulting path or URL are printed to stderr."
    )]
    pub share: Option<ShareMode>,

    /// Base URL of a result service for --share (also `share_endpoint` in config)
    ///
    /// The service must implement the contract in docs/SHARE_SERVER.md.
    /// There is no default endpoint.
    #[arg(
        long,
        value_name = "URL",
        value_hint = clap::ValueHint::Url,
        long_help = "Base URL of a result service used by --share, e.g. https://share.example.\nMust be https (plain http only for localhost). Implements the contract in\ndocs/SHARE_SERVER.md. There is no built-in default endpoint. Can also be set as\n`share_endpoint` in the config file."
    )]
    pub share_endpoint: Option<String>,

    /// Where --share=local writes the report (file or directory)
    #[arg(
        long,
        value_name = "PATH",
        requires = "share",
        long_help = "Where a local report is written: a file path, or an existing directory in\nwhich the default name netspeed-<UTC time>-<short hash>.html is used. The default\nis the current directory."
    )]
    pub share_out: Option<std::path::PathBuf>,

    /// Redact IP, ISP, location, server host and server distance from the shared result
    #[arg(
        long,
        requires = "share",
        long_help = "Redact the client IP, ISP, approximate location, the speedtest server host and\nthe distance to the server from the shared result. Metrics are kept. The hash covers the redacted result."
    )]
    pub share_anonymize: bool,

    /// Ed25519 private key (PKCS#8 PEM) used to sign the shared result
    #[arg(
        long,
        value_name = "PATH",
        long_help = "Path to an Ed25519 private key in PKCS#8 PEM format, used to sign the content\nhash so a third party can verify the report offline with your public key. Create\none with: openssl genpkey -algorithm ed25519 -out signing-key.pem\nCan also be set as `share_sign_key` in the config file."
    )]
    pub share_sign_key: Option<std::path::PathBuf>,

    /// Measure one explicit server instead of discovering speedtest.net servers
    ///
    /// For benchmarks and tests against a controlled host (see benchmarks/README.md).
    /// Skips speedtest.net discovery and client IP lookup, so no result is tied to a
    /// real speedtest.net server. With `--protocol raw` the raw TCP port is the
    /// URL's port, or 8080 when the URL has none.
    #[arg(long, value_name = "URL", value_hint = clap::ValueHint::Url, hide = true, conflicts_with = "list")]
    pub server_url: Option<String>,

    /// Measure a self-hosted Netspeed Probe instead of speedtest.net
    ///
    /// The result describes the path to that Probe, not the internet connection in
    /// general. Skips speedtest.net discovery, client location and IP lookup; it never
    /// falls back to speedtest.net, follows redirects, or uses a proxy. Plain `http`
    /// URLs only (for example http://127.0.0.1:8787); start the Probe with `netspeed-probe`.
    #[arg(
        long,
        value_name = "URL",
        value_hint = clap::ValueHint::Url,
        conflicts_with_all = ["list", "server_url", "server", "exclude", "share", "share_endpoint", "share_out"],
        long_help = "Measure a self-hosted Netspeed Probe (the netspeed-probe binary) instead of\nspeedtest.net. The result describes the path to that Probe, not the internet\nconnection in general.\n\nNo speedtest.net server list, client location or IP lookup is requested, and there\nis no fallback: an unreachable, wrong or incompatible Probe fails the run. Redirects\nand proxies are not used. Only plain http URLs are accepted, for example\nhttp://127.0.0.1:8787. Requires --protocol http (the default)."
    )]
    pub probe_url: Option<String>,

    /// Remove the byte cap entirely (no 256 MiB limit)
    ///
    /// Intended for controlled environments where data usage is not a concern.
    /// A hard safety timeout of 120 seconds still applies.
    #[arg(long, action = ArgAction::Set, default_missing_value = "true", num_args = 0..=1)]
    pub unlimited_bytes: Option<bool>,

    /// Open a full-screen interactive session to run and cancel tests (R run, Esc cancel, ? help, Q quit)
    ///
    /// Cannot be combined with --quiet, --list, --history, --share or a machine-readable
    /// format (--format, --json, --csv, --simple). A format set only in the config file
    /// is ignored instead of refused: the interactive session always shows the card report.
    #[arg(
        long,
        long_help = "Open a full-screen interactive session: press R to run a test, watch it\nlive, then press R again to rerun. Esc cancels a running test or closes help;\n? opens help; Q quits (cancelling first if a test is running). Options that\nshape a test (server, Probe URL, profile, protocol, duration, skipped phases)\napply to every run; finished runs are saved to history unless history is\nturned off.\n\nRefused, with a configuration error, when input or output is not a terminal,\nwhen the terminal cannot support full-screen use, or together with --quiet,\n--list, --history, --share or a machine-readable format (--format, --json,\n--csv, --simple). A format set only in the config file is ignored instead:\nthe interactive session always shows the card report."
    )]
    pub interactive: bool,
}

/// Parse a duration like `10s`, `30s`, `2m`, `1h`, `1m30s`, `500ms`, or a bare
/// number of seconds. Kept dependency-free because `build.rs` includes this file.
pub(crate) fn parse_duration_value(s: &str) -> Result<std::time::Duration, String> {
    let original = s;
    let mut rest = s.trim();
    if rest.is_empty() {
        return Err(format!("Invalid duration: '{original}'"));
    }
    let mut total = std::time::Duration::ZERO;
    let mut saw_component = false;
    while !rest.is_empty() {
        let num_end = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(rest.len());
        if num_end == 0 {
            return Err(format!("Invalid duration: '{original}'"));
        }
        let value: f64 = rest[..num_end]
            .parse()
            .map_err(|_| format!("Invalid duration: '{original}'"))?;
        if !value.is_finite() || value < 0.0 {
            return Err(format!("Invalid duration: '{original}'"));
        }
        let after = &rest[num_end..];
        let (unit_secs, unit_len): (f64, usize) = if let Some(r) = after.strip_prefix("ms") {
            let _ = r;
            (0.001, 2)
        } else if let Some(_r) = after.strip_prefix("s") {
            (1.0, 1)
        } else if after.starts_with('m') {
            (60.0, 1)
        } else if after.starts_with('h') {
            (3600.0, 1)
        } else if after.is_empty() {
            (1.0, 0)
        } else {
            return Err(format!("Invalid duration: '{original}'"));
        };
        total += std::time::Duration::from_secs_f64(value * unit_secs);
        saw_component = true;
        rest = &after[unit_len..];
        // A bare number is only valid as the whole value.
        if unit_len == 0 && !rest.is_empty() {
            return Err(format!("Invalid duration: '{original}'"));
        }
    }
    if !saw_component || total.is_zero() {
        return Err(format!(
            "Invalid duration: '{original}'. Duration must be greater than 0 (e.g. 10s, 30s, 60s)"
        ));
    }
    Ok(total)
}

fn validate_csv_delimiter(s: &str) -> Result<char, String> {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() != 1 {
        return Err("CSV delimiter must be a single character".to_string());
    }

    let delimiter = chars[0];
    if !",;|\\t".contains(delimiter) {
        return Err(format!(
            "Invalid CSV delimiter '{delimiter}'. Must be one of: comma, semicolon, pipe, or tab"
        ));
    }

    Ok(delimiter)
}

fn validate_timeout(s: &str) -> Result<u64, String> {
    let timeout: u64 = s
        .parse()
        .map_err(|_| format!("Invalid timeout value: '{s}'"))?;
    if timeout == 0 {
        return Err("Timeout must be greater than 0".to_string());
    }
    if timeout > 300 {
        return Err("Timeout must be 300 seconds or less".to_string());
    }
    Ok(timeout)
}

fn validate_tls_version(s: &str) -> Result<String, String> {
    let normalized = s.to_lowercase();
    if normalized == "1.2" || normalized == "1.3" {
        Ok(normalized)
    } else {
        Err("TLS version must be '1.2' or '1.3'".to_string())
    }
}

fn validate_ca_cert_path(s: &str) -> Result<String, String> {
    let path = std::path::Path::new(s);
    if !path.exists() {
        return Err(format!(
            "CA certificate file not found: {s}\nUse a valid PEM/DER file or omit --ca-cert to use the bundled trust roots."
        ));
    }
    if !path.is_file() {
        return Err(format!(
            "CA certificate path is not a file: {s}\nUse a valid PEM/DER file or omit --ca-cert to use the bundled trust roots."
        ));
    }
    Ok(s.to_string())
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum ShellType {
    Bash,
    Zsh,
    Fish,
    #[value(name = "powershell")]
    PowerShell,
    Elvish,
}

/// Unified output format selection (supersedes --json, --csv, --simple).
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum OutputFormatType {
    /// Machine-readable JSON output
    Json,
    /// JSON Lines for logging (one JSON object per line)
    Jsonl,
    /// CSV format for spreadsheet analysis
    Csv,
    /// Ultra-minimal: just grade + speeds (e.g., "B+ 150.5↓ 25.3↑ 12ms")
    Minimal,
    /// Minimal one-line summary
    Simple,
    /// Key metrics with quality ratings
    Compact,
    /// Full analysis with per-metric grades
    Detailed,
    /// Latency, download and upload cards with grades (default)
    Dashboard,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_minimal_ascii_switch_is_distinct_from_format() {
        let args = Args::parse_from(["netspeed-cli", "--minimal"]);
        assert_eq!(args.minimal, Some(true));
        assert!(args.format.is_none());

        let args = Args::parse_from(["netspeed-cli", "--format", "minimal"]);
        assert_eq!(args.minimal, None);
        assert_eq!(args.format, Some(OutputFormatType::Minimal));
    }

    #[test]
    fn test_boolean_switches_keep_explicit_values() {
        let args = Args::parse_from(["netspeed-cli", "--no-upload"]);
        assert_eq!(args.no_upload, Some(true));

        let args = Args::parse_from(["netspeed-cli", "--no-upload=false"]);
        assert_eq!(args.no_upload, Some(false));
    }

    #[test]
    fn share_is_off_by_default() {
        let args = Args::parse_from(["netspeed-cli"]);
        assert_eq!(args.share, None);
        assert_eq!(args.share_endpoint, None);
        assert!(!args.share_anonymize);
        assert!(args.share_out.is_none());
        assert!(args.share_sign_key.is_none());
    }

    #[test]
    fn bare_share_means_auto_and_modes_need_an_equals_sign() {
        let args = Args::parse_from(["netspeed-cli", "--share"]);
        assert_eq!(args.share, Some(ShareMode::Auto));

        let args = Args::parse_from(["netspeed-cli", "--share=local"]);
        assert_eq!(args.share, Some(ShareMode::Local));

        let args = Args::parse_from(["netspeed-cli", "--share=url"]);
        assert_eq!(args.share, Some(ShareMode::Url));

        assert!(Args::try_parse_from(["netspeed-cli", "--share=bogus"]).is_err());
        // `--share local` must not silently consume a value.
        assert!(Args::try_parse_from(["netspeed-cli", "--share", "local"]).is_err());
    }

    #[test]
    fn share_options_parse_and_require_share_where_meaningless_alone() {
        let args = Args::parse_from([
            "netspeed-cli",
            "--share=local",
            "--share-endpoint",
            "https://share.example",
            "--share-out",
            "reports",
            "--share-anonymize",
            "--share-sign-key",
            "signing-key.pem",
        ]);
        assert_eq!(
            args.share_endpoint.as_deref(),
            Some("https://share.example")
        );
        assert_eq!(args.share_out, Some(std::path::PathBuf::from("reports")));
        assert!(args.share_anonymize);
        assert_eq!(
            args.share_sign_key,
            Some(std::path::PathBuf::from("signing-key.pem"))
        );

        assert!(Args::try_parse_from(["netspeed-cli", "--share-anonymize"]).is_err());
        assert!(Args::try_parse_from(["netspeed-cli", "--share-out", "x"]).is_err());
        // The endpoint and key may come from the config file, so they stand alone.
        assert!(
            Args::try_parse_from(["netspeed-cli", "--share-endpoint", "https://x.example"]).is_ok()
        );
    }

    #[test]
    fn server_url_is_hidden_and_cannot_be_combined_with_list() {
        use clap::CommandFactory as _;
        let args = Args::parse_from(["netspeed-cli", "--server-url", "http://127.0.0.1:8080"]);
        assert_eq!(args.server_url.as_deref(), Some("http://127.0.0.1:8080"));
        assert!(
            Args::try_parse_from(["netspeed-cli", "--server-url", "http://x", "--list"]).is_err()
        );

        let command = Args::command();
        let arg = command
            .get_arguments()
            .find(|a| a.get_id() == "server_url")
            .expect("server_url argument");
        assert!(
            arg.is_hide_set(),
            "--server-url is for benchmarks and tests only"
        );
    }

    #[test]
    fn methodology_flag_parses() {
        assert!(Args::parse_from(["netspeed-cli", "--methodology"]).methodology);
        assert!(!Args::parse_from(["netspeed-cli"]).methodology);
    }

    #[test]
    fn no_live_ui_flag_is_explicitly_available() {
        let args = Args::parse_from(["netspeed-cli", "--no-live-ui"]);
        assert!(args.no_live_ui);
    }

    #[test]
    fn test_validate_csv_delimiter_comma() {
        assert!(validate_csv_delimiter(",").is_ok());
    }

    #[test]
    fn test_validate_csv_delimiter_semicolon() {
        assert!(validate_csv_delimiter(";").is_ok());
    }

    #[test]
    fn test_validate_csv_delimiter_pipe() {
        assert!(validate_csv_delimiter("|").is_ok());
    }

    #[test]
    fn test_validate_csv_delimiter_invalid() {
        assert!(validate_csv_delimiter("a").is_err());
    }

    #[test]
    fn test_validate_csv_delimiter_multiple_chars() {
        assert!(validate_csv_delimiter(",,,").is_err());
    }

    #[test]
    fn test_validate_ip_address_valid() {
        assert!(validate_ip_address("192.168.1.1").is_ok());
    }

    #[test]
    fn test_validate_ip_address_localhost() {
        assert!(validate_ip_address("127.0.0.1").is_ok());
    }

    #[test]
    fn test_validate_ip_address_invalid_format() {
        assert!(validate_ip_address("192.168.1").is_err());
    }

    #[test]
    fn test_validate_ip_address_invalid_octet() {
        assert!(validate_ip_address("192.168.1.999").is_err());
    }

    #[test]
    fn test_validate_timeout_valid() {
        assert!(validate_timeout("10").is_ok());
    }

    #[test]
    fn test_validate_timeout_min() {
        assert!(validate_timeout("1").is_ok());
    }

    #[test]
    fn test_validate_timeout_max() {
        assert!(validate_timeout("300").is_ok());
    }

    #[test]
    fn test_validate_timeout_zero() {
        let result = validate_timeout("0");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("greater than 0"));
    }

    #[test]
    fn test_validate_timeout_too_large() {
        let result = validate_timeout("301");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("300 seconds or less"));
    }

    #[test]
    fn test_validate_timeout_invalid() {
        assert!(validate_timeout("abc").is_err());
    }

    #[test]
    fn test_validate_tls_version_valid_12() {
        assert_eq!(validate_tls_version("1.2"), Ok("1.2".to_string()));
    }

    #[test]
    fn test_validate_tls_version_valid_13() {
        assert_eq!(validate_tls_version("1.3"), Ok("1.3".to_string()));
    }

    #[test]
    fn test_validate_tls_version_case_insensitive() {
        assert_eq!(validate_tls_version("1.2"), Ok("1.2".to_string()));
        assert_eq!(validate_tls_version("1.3"), Ok("1.3".to_string()));
    }

    #[test]
    fn test_validate_tls_version_invalid() {
        assert!(validate_tls_version("1.1").is_err());
        assert!(validate_tls_version("2.0").is_err());
        assert!(validate_tls_version("TLS1.2").is_err());
        assert!(validate_tls_version("").is_err());
    }

    #[test]
    fn test_validate_ca_cert_path_valid() {
        // Create a temp file to test the success path
        let temp_dir = std::env::temp_dir();
        let cert_path = temp_dir.join("test_ca_cert_validate.pem");
        std::fs::write(&cert_path, "dummy cert content").ok();

        let result = validate_ca_cert_path(cert_path.to_str().unwrap());
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), cert_path.to_str().unwrap());

        // Clean up
        std::fs::remove_file(&cert_path).ok();
    }

    #[test]
    fn test_validate_ca_cert_path_not_found() {
        let result = validate_ca_cert_path("/nonexistent/path/to/cert.pem");
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.contains("not found"));
        assert!(err.contains("/nonexistent/path/to/cert.pem"));
        assert!(err.contains("bundled trust roots"));
    }

    #[test]
    fn test_validate_ca_cert_path_is_directory() {
        // Use temp directory (cross-platform - works on Windows too)
        // Use tempfile::TempDir for guaranteed unique directory
        let temp_dir = tempfile::TempDir::new().unwrap();
        let result = validate_ca_cert_path(temp_dir.path().to_str().unwrap());
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.contains("not a file"));
    }

    #[test]
    fn test_parse_duration_values() {
        assert_eq!(
            parse_duration_value("30s").unwrap(),
            std::time::Duration::from_secs(30)
        );
        assert_eq!(
            parse_duration_value("2m").unwrap(),
            std::time::Duration::from_secs(120)
        );
        assert_eq!(
            parse_duration_value("1m30s").unwrap(),
            std::time::Duration::from_secs(90)
        );
        assert_eq!(
            parse_duration_value("500ms").unwrap(),
            std::time::Duration::from_millis(500)
        );
        assert_eq!(
            parse_duration_value("45").unwrap(),
            std::time::Duration::from_secs(45)
        );
    }

    #[test]
    fn test_parse_duration_rejects_zero_and_garbage() {
        assert!(parse_duration_value("0s").is_err());
        assert!(parse_duration_value("abc").is_err());
        assert!(parse_duration_value("").is_err());
        assert!(parse_duration_value("-5s").is_err());
    }

    #[test]
    fn test_protocol_flag_values() {
        let args = Args::parse_from(["netspeed-cli", "--protocol", "raw"]);
        assert_eq!(args.protocol, Some(TransportType::Raw));
        let args = Args::parse_from(["netspeed-cli", "--protocol", "tcp"]);
        assert_eq!(args.protocol, Some(TransportType::Raw));
        let args = Args::parse_from(["netspeed-cli", "--protocol", "auto"]);
        assert_eq!(args.protocol, Some(TransportType::Auto));
        let args = Args::parse_from(["netspeed-cli"]);
        assert_eq!(args.protocol, None);
    }

    #[test]
    fn test_duration_and_unlimited_flags() {
        let args = Args::parse_from(["netspeed-cli", "--duration", "30s"]);
        assert_eq!(args.duration, Some(std::time::Duration::from_secs(30)));
        assert_eq!(args.unlimited_bytes, None);
        let args = Args::parse_from(["netspeed-cli", "--unlimited-bytes"]);
        assert_eq!(args.unlimited_bytes, Some(true));
    }
}
