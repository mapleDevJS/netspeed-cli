// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Merged `--share` settings.

use std::path::PathBuf;

use super::{File, ShareSource};
use crate::cli::ShareMode;

/// Result-sharing configuration (CLI over config file).
///
/// Sharing happens only when [`mode`](Self::mode) is `Some`, which requires the
/// `--share` flag. File settings supply defaults for the endpoint, signing key
/// and anonymization but never turn sharing on by themselves.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShareConfig {
    /// Requested share mode; `None` when `--share` was not passed
    pub mode: Option<ShareMode>,
    /// Base URL of the result service
    pub endpoint: Option<String>,
    /// Where a local report is written (file or directory)
    pub out: Option<PathBuf>,
    /// Redact IP, ISP, location and server host
    pub anonymize: bool,
    /// Ed25519 PKCS#8 PEM private key used to sign the content hash
    pub sign_key: Option<PathBuf>,
}

impl ShareConfig {
    /// Merge CLI input with the config file.
    #[must_use]
    pub(crate) fn from_source(source: &ShareSource, file: &File) -> Self {
        Self {
            mode: source.mode,
            endpoint: source
                .endpoint
                .clone()
                .or_else(|| file.share_endpoint.clone())
                .map(|e| e.trim().to_string())
                .filter(|e| !e.is_empty()),
            out: source.out.clone(),
            anonymize: source.anonymize || file.share_anonymize.unwrap_or(false),
            sign_key: source
                .sign_key
                .clone()
                .or_else(|| file.share_sign_key.as_ref().map(PathBuf::from)),
        }
    }

    /// Check the settings a share request depends on.
    ///
    /// Returns the first problem as a message suitable for the user. Passes when
    /// sharing was not requested.
    ///
    /// # Errors
    ///
    /// Returns a message when `--share=url` has no endpoint or the endpoint is
    /// not a usable URL.
    pub fn validate(&self) -> Result<(), String> {
        let Some(mode) = self.mode else {
            return Ok(());
        };
        match (&self.endpoint, mode) {
            (None, ShareMode::Url) => Err(
                "--share=url requires a share endpoint: pass --share-endpoint <URL> or set \
                 `share_endpoint` in the config file"
                    .to_string(),
            ),
            (None, _) => Ok(()),
            (Some(endpoint), _) => validate_endpoint(endpoint),
        }
    }
}

/// Endpoints must be `https`, except plain `http` for loopback hosts so a
/// self-hosted service can be tried locally. Credentials in the URL are refused.
fn validate_endpoint(endpoint: &str) -> Result<(), String> {
    let url = url::Url::parse(endpoint).map_err(|e| {
        format!(
            "Invalid share endpoint '{endpoint}': {e}. Expected a URL like https://share.example"
        )
    })?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err("The share endpoint must not contain credentials".to_string());
    }
    let loopback = match url.host() {
        Some(url::Host::Domain(domain)) => domain.eq_ignore_ascii_case("localhost"),
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    };
    match url.scheme() {
        "https" => Ok(()),
        "http" if loopback => Ok(()),
        "http" => Err(format!(
            "The share endpoint '{endpoint}' must use https (plain http is only allowed for localhost)"
        )),
        other => Err(format!(
            "The share endpoint must be an https URL, not '{other}'"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(mode: Option<ShareMode>, endpoint: Option<&str>) -> ShareConfig {
        ShareConfig {
            mode,
            endpoint: endpoint.map(str::to_string),
            ..Default::default()
        }
    }

    #[test]
    fn not_requested_is_always_valid() {
        assert!(config(None, None).validate().is_ok());
        assert!(config(None, Some("ftp://nonsense")).validate().is_ok());
    }

    #[test]
    fn url_mode_without_endpoint_is_an_error() {
        let err = config(Some(ShareMode::Url), None).validate().unwrap_err();
        assert!(err.contains("--share=url requires a share endpoint"));
    }

    #[test]
    fn auto_and_local_do_not_need_an_endpoint() {
        assert!(config(Some(ShareMode::Auto), None).validate().is_ok());
        assert!(config(Some(ShareMode::Local), None).validate().is_ok());
    }

    #[test]
    fn endpoint_scheme_rules() {
        let ok = |e: &str| config(Some(ShareMode::Url), Some(e)).validate().is_ok();
        assert!(ok("https://share.example"));
        assert!(ok("https://share.example/base/"));
        assert!(ok("http://localhost:8080"));
        assert!(ok("http://127.0.0.1:9000"));
        assert!(ok("http://[::1]:9000"));
        assert!(!ok("http://share.example"));
        assert!(!ok("ftp://share.example"));
        assert!(!ok("not a url"));
        assert!(!ok("https://user:pass@share.example"));
        assert!(!ok("http://localhost.evil.example"));
    }

    #[test]
    fn cli_endpoint_wins_over_file() {
        let source = ShareSource {
            mode: Some(ShareMode::Auto),
            endpoint: Some("https://cli.example".into()),
            ..Default::default()
        };
        let file = File {
            share_endpoint: Some("https://file.example".into()),
            ..Default::default()
        };
        assert_eq!(
            ShareConfig::from_source(&source, &file).endpoint.as_deref(),
            Some("https://cli.example")
        );
    }

    #[test]
    fn file_supplies_defaults_but_never_enables_sharing() {
        let file = File {
            share_endpoint: Some(" https://file.example ".into()),
            share_anonymize: Some(true),
            share_sign_key: Some("keys/signing".into()),
            ..Default::default()
        };
        let merged = ShareConfig::from_source(&ShareSource::default(), &file);
        assert_eq!(merged.mode, None);
        assert_eq!(merged.endpoint.as_deref(), Some("https://file.example"));
        assert!(merged.anonymize);
        assert_eq!(merged.sign_key, Some(PathBuf::from("keys/signing")));
    }

    #[test]
    fn blank_endpoint_is_treated_as_unset() {
        let file = File {
            share_endpoint: Some("   ".into()),
            ..Default::default()
        };
        assert_eq!(
            ShareConfig::from_source(&ShareSource::default(), &file).endpoint,
            None
        );
    }
}
