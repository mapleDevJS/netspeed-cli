// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Permalink upload to a self-hosted result service.
//!
//! The wire contract is specified in `docs/SHARE_SERVER.md`. The request body
//! is the canonical payload, byte for byte, so the server can recompute the
//! SHA-256 and compare it with the `X-Netspeed-Sha256` header.

use std::time::Duration;

use serde::Deserialize;

use super::sign::SignatureInfo;
use crate::error::Error;

/// Path appended to the configured endpoint.
pub const UPLOAD_PATH: &str = "/api/v1/results";

/// Largest response body accepted from a share endpoint.
const MAX_RESPONSE_BYTES: usize = 16 * 1024;

/// A stored result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uploaded {
    /// Stable, read-only permalink.
    pub url: String,
    /// Server-assigned identifier, if the server returned one.
    pub id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct UploadResponse {
    url: String,
    #[serde(default)]
    id: Option<String>,
}

/// Full upload URL for `endpoint`.
#[must_use]
pub fn results_url(endpoint: &str) -> String {
    format!("{}{UPLOAD_PATH}", endpoint.trim_end_matches('/'))
}

/// Upload the canonical payload and return the permalink.
///
/// # Errors
///
/// Returns [`Error::ShareFailure`] if the endpoint is unreachable, answers with
/// a non-success status, or returns a response that is not the documented JSON.
pub async fn upload(
    client: &reqwest::Client,
    endpoint: &str,
    canonical: &str,
    hash: &str,
    signature: Option<&SignatureInfo>,
    timeout: Duration,
) -> Result<Uploaded, Error> {
    let mut request = client
        .post(results_url(endpoint))
        .timeout(timeout)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .header("X-Netspeed-Sha256", hash)
        .body(canonical.to_string());
    if let Some(sig) = signature {
        request = request
            .header("X-Netspeed-Signature-Algorithm", sig.algorithm)
            .header("X-Netspeed-Signature", &sig.signature_hex)
            .header("X-Netspeed-Public-Key", &sig.public_key_hex);
    }

    let mut response = request
        .send()
        .await
        .map_err(|e| Error::ShareFailure(format!("could not reach the share endpoint: {e}")))?;

    let status = response.status();
    if !status.is_success() {
        return Err(Error::ShareFailure(format!(
            "the share endpoint answered HTTP {status}"
        )));
    }

    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| Error::ShareFailure(format!("could not read the share response: {e}")))?
    {
        if body.len() + chunk.len() > MAX_RESPONSE_BYTES {
            return Err(Error::ShareFailure(
                "the share response is larger than 16 KiB".to_string(),
            ));
        }
        body.extend_from_slice(&chunk);
    }
    parse_response(&body)
}

fn parse_response(body: &[u8]) -> Result<Uploaded, Error> {
    let parsed: UploadResponse = serde_json::from_slice(body).map_err(|_| {
        Error::ShareFailure(
            "the share response is not JSON with a \"url\" field (is this a netspeed share endpoint?)"
                .to_string(),
        )
    })?;
    let url = url::Url::parse(&parsed.url)
        .ok()
        .filter(|u| matches!(u.scheme(), "http" | "https"))
        .ok_or_else(|| {
            Error::ShareFailure("the share response contains an invalid permalink".to_string())
        })?;
    Ok(Uploaded {
        // `Url` percent-encodes control characters, so this is safe to print.
        url: url.to_string(),
        id: parsed
            .id
            .map(|id| crate::terminal::sanitize_display_text(&id, 128)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_url_joins_without_double_slash() {
        assert_eq!(
            results_url("https://share.example/"),
            "https://share.example/api/v1/results"
        );
        assert_eq!(
            results_url("https://share.example/base"),
            "https://share.example/base/api/v1/results"
        );
    }

    #[test]
    fn parses_documented_response() {
        let uploaded =
            parse_response(br#"{"id":"abc123","url":"https://share.example/r/abc123"}"#).unwrap();
        assert_eq!(uploaded.url, "https://share.example/r/abc123");
        assert_eq!(uploaded.id.as_deref(), Some("abc123"));
    }

    #[test]
    fn id_is_optional() {
        let uploaded = parse_response(br#"{"url":"https://share.example/r/1"}"#).unwrap();
        assert_eq!(uploaded.id, None);
    }

    #[test]
    fn rejects_non_json_and_missing_url() {
        assert!(parse_response(b"<html>ok</html>").is_err());
        assert!(parse_response(br#"{"id":"x"}"#).is_err());
    }

    #[test]
    fn rejects_non_http_permalinks() {
        assert!(parse_response(br#"{"url":"javascript:alert(1)"}"#).is_err());
        assert!(parse_response(br#"{"url":"file:///etc/passwd"}"#).is_err());
        assert!(parse_response(br#"{"url":"not a url"}"#).is_err());
    }

    #[test]
    fn control_characters_in_the_permalink_are_percent_encoded() {
        let uploaded =
            parse_response(b"{\"url\":\"https://share.example/r/\\u001b[31mx\"}").unwrap();
        assert!(!uploaded.url.contains('\u{1b}'));
    }
}
