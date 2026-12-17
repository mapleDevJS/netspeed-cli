// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Opt-in result sharing (`--share`).
//!
//! A run can be published as a permalink on a self-hosted result service, or
//! written as a self-contained HTML report that carries a SHA-256 content hash
//! and an optional Ed25519 signature. Nothing here runs unless `--share` was
//! passed.
//!
//! - [`payload`]: the JSON document that is shared (with optional anonymization)
//! - [`canonical`]: deterministic serialization and hashing
//! - [`sign`]: optional Ed25519 signature over the hash
//! - [`report`]: the HTML report
//! - [`upload`]: permalink upload client

pub mod canonical;
pub mod payload;
pub mod report;
pub mod sign;
pub mod upload;

use std::path::PathBuf;
use std::time::Duration;

use serde_json::Value;

pub use payload::{ShareContext, build_payload};
pub use sign::{SignatureInfo, Signer};

use crate::cli::ShareMode;
use crate::config::ShareConfig;
use crate::error::Error;
use crate::types::TestResult;

/// A payload ready to be written or uploaded.
#[derive(Debug, Clone)]
pub struct PreparedShare {
    /// The payload value.
    pub payload: Value,
    /// Canonical JSON bytes of `payload`: what is hashed, signed and uploaded.
    pub canonical: String,
    /// Lowercase hex SHA-256 of `canonical`.
    pub hash: String,
    /// Signature over `hash`, when a signing key is configured.
    pub signature: Option<SignatureInfo>,
}

/// How a result was shared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShareMethod {
    /// Uploaded; the permalink is in [`ShareOutcome::url`].
    Permalink,
    /// Written as a local report because local mode was requested.
    Local,
    /// Written as a local report because no endpoint is configured or the upload failed.
    LocalFallback,
}

/// What [`run`] produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareOutcome {
    /// How the result was shared.
    pub method: ShareMethod,
    /// SHA-256 of the shared payload.
    pub hash: String,
    /// Whether the payload was signed.
    pub signed: bool,
    /// Path of the local report, if one was written.
    pub path: Option<PathBuf>,
    /// Permalink, if the result was uploaded.
    pub url: Option<String>,
}

/// Validate share settings before a test runs, so mistakes fail in milliseconds
/// instead of after a long measurement. Does nothing when `--share` is absent.
///
/// # Errors
///
/// Returns an error when `--share=url` has no endpoint, the endpoint is not a
/// usable URL, or the signing key cannot be loaded.
pub fn preflight(config: &ShareConfig) -> Result<(), Error> {
    if config.mode.is_none() {
        return Ok(());
    }
    config.validate().map_err(Error::context)?;
    if let Some(path) = &config.sign_key {
        Signer::load(path)?;
    }
    Ok(())
}

/// Canonicalize, hash and optionally sign `result`.
///
/// Deterministic: the same inputs always give the same hash.
///
/// # Errors
///
/// Returns [`Error::ParseJson`] if the result cannot be serialized.
pub fn prepare(
    result: &TestResult,
    context: &ShareContext,
    anonymize: bool,
    signer: Option<&Signer>,
) -> Result<PreparedShare, Error> {
    let payload = build_payload(result, context, anonymize)?;
    let canonical = canonical::canonical_json(&payload);
    let hash = canonical::sha256_hex(canonical.as_bytes());
    let signature = signer.map(|s| s.sign(&hash));
    Ok(PreparedShare {
        payload,
        canonical,
        hash,
        signature,
    })
}

/// Default report file name: `netspeed-<UTC time>-<8 hex of hash>.html`.
#[must_use]
pub fn default_file_name(timestamp: &str, hash: &str) -> String {
    let time: String = timestamp
        .get(..19)
        .unwrap_or("")
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == 'T')
        .collect();
    let time = if time.len() == 15 {
        format!("{time}Z")
    } else {
        "unknown-time".to_string()
    };
    let short: String = hash.chars().take(8).collect();
    format!("netspeed-{time}-{short}.html")
}

/// What leaves the machine, in plain words. Printed before every share.
#[must_use]
pub fn privacy_notice(endpoint: Option<&str>, anonymize: bool) -> String {
    let contents = if anonymize {
        "speed, latency, jitter and packet-loss measurements, test settings, and the \
         speedtest server's id, name, sponsor and country. Your IP address, ISP, approximate \
         location, the server host and the distance to the server are redacted."
    } else {
        "speed, latency, jitter and packet-loss measurements, test settings, the speedtest \
         server's id, name, sponsor, country, host and distance, your public IP address, \
         your approximate location and your ISP."
    };
    let hint = if anonymize {
        ""
    } else {
        " Use --share-anonymize to redact identifying fields."
    };
    match endpoint {
        Some(endpoint) => format!(
            "Sharing uploads this result to {endpoint}: {contents} Anyone with the link can \
             read it.{hint}"
        ),
        None => format!(
            "Writing a local report (nothing is uploaded). It contains: {contents} Share the \
             file only with people you trust.{hint}"
        ),
    }
}

/// Share `result` according to `config`.
///
/// `notify` receives every user-facing line (privacy notice, fallback notices,
/// final path or URL); the caller decides where it goes. The upload uses
/// `client`, so the run's TLS settings apply.
///
/// # Errors
///
/// - [`Error::ShareFailure`] when `--share=url` cannot upload.
/// - An I/O error when a local report cannot be written.
/// - An error when the signing key cannot be loaded.
pub async fn run(
    config: &ShareConfig,
    result: &TestResult,
    context: &ShareContext,
    client: &reqwest::Client,
    timeout: Duration,
    notify: &mut (dyn FnMut(&str) + Send),
) -> Result<ShareOutcome, Error> {
    let signer = config.sign_key.as_deref().map(Signer::load).transpose()?;
    let prepared = prepare(result, context, config.anonymize, signer.as_ref())?;
    let signed = prepared.signature.is_some();
    let mode = config.mode.unwrap_or_default();
    let endpoint = config.endpoint.as_deref();

    let local = |method: ShareMethod,
                 notify: &mut (dyn FnMut(&str) + Send)|
     -> Result<ShareOutcome, Error> {
        let path = write_local(config, result, &prepared)?;
        notify(&format!("Local report written to {}", path.display()));
        notify(&format!("SHA-256: {}", prepared.hash));
        Ok(ShareOutcome {
            method,
            hash: prepared.hash.clone(),
            signed,
            path: Some(path),
            url: None,
        })
    };

    match (mode, endpoint) {
        (ShareMode::Local, _) => {
            notify(&privacy_notice(None, config.anonymize));
            local(ShareMethod::Local, notify)
        }
        (ShareMode::Url, None) => Err(Error::context(
            "--share=url requires a share endpoint: pass --share-endpoint <URL> or set \
             `share_endpoint` in the config file",
        )),
        (ShareMode::Auto, None) => {
            notify(
                "No share endpoint is configured (--share-endpoint or `share_endpoint` in the \
                 config file); writing a local report instead.",
            );
            notify(&privacy_notice(None, config.anonymize));
            local(ShareMethod::LocalFallback, notify)
        }
        (ShareMode::Url | ShareMode::Auto, Some(endpoint)) => {
            notify(&privacy_notice(Some(endpoint), config.anonymize));
            let uploaded = upload::upload(
                client,
                endpoint,
                &prepared.canonical,
                &prepared.hash,
                prepared.signature.as_ref(),
                timeout,
            )
            .await;
            match uploaded {
                Ok(uploaded) => {
                    notify(&format!("Share URL: {}", uploaded.url));
                    notify(&format!("SHA-256: {}", prepared.hash));
                    Ok(ShareOutcome {
                        method: ShareMethod::Permalink,
                        hash: prepared.hash.clone(),
                        signed,
                        path: None,
                        url: Some(uploaded.url),
                    })
                }
                Err(error) if mode == ShareMode::Url => Err(error),
                Err(error) => {
                    notify(&format!(
                        "Warning: {error}; writing a local report instead."
                    ));
                    local(ShareMethod::LocalFallback, notify)
                }
            }
        }
    }
}

fn write_local(
    config: &ShareConfig,
    result: &TestResult,
    prepared: &PreparedShare,
) -> Result<PathBuf, Error> {
    let file_name = default_file_name(&result.timestamp, &prepared.hash);
    let path = match &config.out {
        Some(out) if out.is_dir() => out.join(file_name),
        Some(out) => out.clone(),
        None => PathBuf::from(file_name),
    };
    let html = report::render_html(
        &prepared.payload,
        &prepared.canonical,
        &prepared.hash,
        prepared.signature.as_ref(),
    );
    std::fs::write(&path, html).map_err(|e| {
        Error::with_source(format!("Cannot write share report {}", path.display()), e)
    })?;
    Ok(std::fs::canonicalize(&path).unwrap_or(path))
}

#[cfg(test)]
mod tests;
