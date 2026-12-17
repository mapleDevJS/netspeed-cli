// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Builds the JSON document that is hashed, signed, uploaded and embedded.

use serde_json::{Map, Value};

use crate::error::Error;
use crate::types::{Server, TestResult};

/// Payload schema identifier. Bump it if the payload layout changes.
pub const SCHEMA: &str = "netspeed-share/1";

/// Run details that are not part of [`TestResult`] (so default JSON output stays
/// unchanged) but belong in a shared report.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShareContext {
    /// Host name of the speedtest server that was measured (no port or path).
    pub server_host: Option<String>,
    /// ISP name reported by the speedtest.net config response, if any.
    pub client_isp: Option<String>,
}

impl ShareContext {
    /// Build the context from the selected server and the parsed client info.
    #[must_use]
    pub fn new(server: &Server, client_isp: Option<&str>) -> Self {
        Self {
            server_host: server_host(&server.url),
            client_isp: client_isp
                .map(str::trim)
                .filter(|isp| !isp.is_empty())
                .map(str::to_string),
        }
    }
}

fn server_host(url: &str) -> Option<String> {
    url::Url::parse(url)
        .ok()?
        .host_str()
        .map(str::to_ascii_lowercase)
}

/// Build the payload value for `result`.
///
/// With `anonymize`, the client IP, client location, ISP, server host and the
/// client-to-server distance are removed *before* hashing, so the hash always
/// covers exactly what is shared. The distance goes too: next to the server's
/// name it would place the client on a ring around a known city.
/// ASN is not collected by netspeed-cli and therefore never appears.
///
/// # Errors
///
/// Returns [`Error::ParseJson`] if the result cannot be serialized.
pub fn build_payload(
    result: &TestResult,
    context: &ShareContext,
    anonymize: bool,
) -> Result<Value, Error> {
    let mut result = result.clone();
    if anonymize {
        result.client_ip = None;
        result.client_location = None;
        // A non-finite distance serializes as null, which already means "unknown".
        result.server.distance = f64::INFINITY;
    }

    let mut payload = Map::new();
    payload.insert("schema".into(), Value::from(SCHEMA));
    payload.insert(
        "netspeed_cli_version".into(),
        Value::from(result.version.clone()),
    );
    payload.insert(
        "methodology_version".into(),
        Value::from(result.methodology_version.clone()),
    );
    payload.insert("anonymized".into(), Value::from(anonymize));
    if !anonymize {
        if let Some(host) = &context.server_host {
            payload.insert("server_host".into(), Value::from(host.clone()));
        }
        if let Some(isp) = &context.client_isp {
            payload.insert("client_isp".into(), Value::from(isp.clone()));
        }
    }
    payload.insert("result".into(), serde_json::to_value(&result)?);
    Ok(Value::Object(payload))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> TestResult {
        let mut result = TestResult {
            version: "0.14.0".into(),
            timestamp: "2026-12-15T10:11:12.123456789Z".into(),
            client_ip: Some("203.0.113.9".into()),
            client_location: Some(crate::types::ClientLocation {
                lat: 45.5,
                lon: -73.5,
                city: Some("Montreal".into()),
                country: Some("Canada".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        result.server.distance = 37.4;
        result.download = Some(250_000_000.0);
        result.download_sustained_bps = Some(260_000_000.0);
        result
    }

    fn context() -> ShareContext {
        ShareContext {
            server_host: Some("speedtest.example.net".into()),
            client_isp: Some("Example ISP".into()),
        }
    }

    #[test]
    fn full_payload_contains_identifying_fields() {
        let payload = build_payload(&sample(), &context(), false).unwrap();
        assert_eq!(payload["schema"], SCHEMA);
        assert_eq!(payload["anonymized"], false);
        assert_eq!(payload["server_host"], "speedtest.example.net");
        assert_eq!(payload["client_isp"], "Example ISP");
        assert_eq!(payload["result"]["client_ip"], "203.0.113.9");
        assert_eq!(payload["result"]["client_location"]["city"], "Montreal");
        assert_eq!(payload["result"]["server"]["distance"], 37.4);
    }

    #[test]
    fn anonymized_payload_drops_identifying_fields_but_keeps_metrics() {
        let payload = build_payload(&sample(), &context(), true).unwrap();
        assert_eq!(payload["anonymized"], true);
        assert!(payload.get("server_host").is_none());
        assert!(payload.get("client_isp").is_none());
        assert!(payload["result"]["client_ip"].is_null());
        assert!(payload["result"].get("client_location").is_none());
        assert!(
            payload["result"]["server"]["distance"].is_null(),
            "distance to the server must not narrow down the client's location"
        );
        assert_eq!(payload["result"]["download"], 250_000_000.0);
        assert_eq!(payload["result"]["download_sustained_bps"], 260_000_000.0);

        let text = serde_json::to_string(&payload).unwrap();
        for identifier in [
            "203.0.113.9",
            "Example ISP",
            "speedtest.example.net",
            "Montreal",
            "37.4",
        ] {
            assert!(
                !text.contains(identifier),
                "{identifier} leaked into anonymized payload"
            );
        }
    }

    #[test]
    fn payload_records_versions() {
        let payload = build_payload(&sample(), &context(), false).unwrap();
        assert_eq!(payload["netspeed_cli_version"], "0.14.0");
        assert_eq!(
            payload["methodology_version"],
            crate::methodology::METHODOLOGY_VERSION
        );
    }

    #[test]
    fn server_host_extracts_lowercase_host_only() {
        assert_eq!(
            server_host("http://Speedtest.Example.NET:8080/speedtest/upload.php").as_deref(),
            Some("speedtest.example.net")
        );
        assert_eq!(server_host("not a url"), None);
    }

    #[test]
    fn blank_isp_is_dropped() {
        let server = Server {
            id: "1".into(),
            url: "http://host.example/upload.php".into(),
            name: "n".into(),
            sponsor: "s".into(),
            country: "c".into(),
            lat: 0.0,
            lon: 0.0,
            distance: 0.0,
        };
        assert_eq!(ShareContext::new(&server, Some("  ")).client_isp, None);
        assert_eq!(
            ShareContext::new(&server, Some(" Acme "))
                .client_isp
                .as_deref(),
            Some("Acme")
        );
    }
}
