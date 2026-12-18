// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Client route for a self-hosted Netspeed Probe (`--probe-url`).
//!
//! The Probe serves the same speedtest-style paths as the existing measurement
//! code uses, so only discovery differs: one identity request replaces the
//! speedtest.net server list, client location and IP lookup. A wrong or
//! incompatible endpoint fails here, before any measurement is reported.

use crate::error::Error;
use crate::types::{ProbeTarget, Server};
use reqwest::Client;
use std::time::Duration;

/// Service name a Probe reports in its identity document.
pub const SERVICE_NAME: &str = "netspeed-probe";
/// Probe API version this client understands.
pub const API_VERSION: u32 = 1;
/// Identity document path.
pub const IDENTITY_PATH: &str = "/netspeed-probe/v1/identity";
/// Identity request budget; a Probe on loopback or a LAN answers well inside it.
pub const IDENTITY_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_IDENTITY_BYTES: usize = 4096;

/// Validate a `--probe-url` value and return its normalized form without a trailing slash.
///
/// # Errors
///
/// Returns [`Error::Context`] unless `url` is a plain `http` URL with a host, no
/// credentials, query, fragment or path.
pub fn normalize_url(url: &str) -> Result<String, Error> {
    let parsed = url::Url::parse(url.trim())
        .map_err(|e| Error::context(format!("Invalid --probe-url '{url}': {e}")))?;
    if parsed.scheme() != "http" || parsed.host_str().is_none() {
        return Err(Error::context(format!(
            "Invalid --probe-url '{url}': expected a plain http URL with a host (for example http://127.0.0.1:8787)"
        )));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(Error::context(
            "Invalid --probe-url: credentials in the URL are not supported",
        ));
    }
    if parsed.query().is_some() || parsed.fragment().is_some() || parsed.path() != "/" {
        return Err(Error::context(format!(
            "Invalid --probe-url '{url}': use the Probe address only, without a path, query or fragment"
        )));
    }
    Ok(parsed.as_str().trim_end_matches('/').to_string())
}

#[derive(serde::Deserialize)]
struct Identity {
    service: String,
    api_version: u32,
    version: String,
}

/// Parse an identity document and reject anything that is not a compatible Probe.
///
/// # Errors
///
/// Returns [`Error::NoReachableServers`] when the document is not a compatible Probe identity.
pub fn parse_identity(url: &str, body: &[u8]) -> Result<ProbeTarget, Error> {
    let identity: Identity = serde_json::from_slice(body).map_err(|_| {
        Error::NoReachableServers(format!(
            "{url} is not a Netspeed Probe (the identity response was not understood)"
        ))
    })?;
    if identity.service != SERVICE_NAME {
        return Err(Error::NoReachableServers(format!(
            "{url} is not a Netspeed Probe (service '{}')",
            crate::terminal::sanitize_display_text(&identity.service, 32)
        )));
    }
    if identity.api_version != API_VERSION {
        return Err(Error::NoReachableServers(format!(
            "Netspeed Probe at {url} speaks API version {}, but this client needs version {API_VERSION}",
            identity.api_version
        )));
    }
    Ok(ProbeTarget {
        url: url.to_string(),
        version: crate::terminal::sanitize_display_text(&identity.version, 32),
        api_version: identity.api_version,
    })
}

/// The single measurement target for a verified Probe.
///
/// There is no location: distance is unknown (`null` in JSON) and the country empty.
#[must_use]
pub fn server_for(target: &ProbeTarget) -> Server {
    let endpoint = target
        .url
        .strip_prefix("http://")
        .unwrap_or(&target.url)
        .to_string();
    Server {
        id: "probe".to_string(),
        url: target.url.clone(),
        name: endpoint,
        sponsor: "Netspeed Probe".to_string(),
        country: String::new(),
        lat: 0.0,
        lon: 0.0,
        distance: f64::INFINITY,
    }
}

/// Fetch and verify the identity of the Probe at `url` (already normalized).
///
/// The client must be built with redirects and proxies disabled; a redirect is
/// reported as a failure rather than followed.
///
/// # Errors
///
/// Returns [`Error::NoReachableServers`] when the Probe is unreachable, times
/// out, answers with a non-success status, or is not a compatible Probe.
pub async fn verify(client: &Client, url: &str) -> Result<ProbeTarget, Error> {
    let endpoint = format!("{url}{IDENTITY_PATH}");
    let mut response = client
        .get(&endpoint)
        .timeout(IDENTITY_TIMEOUT)
        .send()
        .await
        .map_err(|e| {
            let reason = if e.is_timeout() {
                "timed out"
            } else {
                "could not be reached"
            };
            Error::NoReachableServers(format!(
                "Netspeed Probe at {url} {reason}; start it with `netspeed-probe` and check the address"
            ))
        })?;
    let status = response.status();
    if !status.is_success() {
        return Err(Error::NoReachableServers(format!(
            "{url} is not a compatible Netspeed Probe (identity request returned HTTP {status})"
        )));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| {
        Error::NoReachableServers(format!("Netspeed Probe at {url} stopped answering"))
    })? {
        body.extend_from_slice(&chunk);
        if body.len() > MAX_IDENTITY_BYTES {
            return Err(Error::NoReachableServers(format!(
                "{url} is not a Netspeed Probe (identity response too large)"
            )));
        }
    }
    parse_identity(url, &body)
}
