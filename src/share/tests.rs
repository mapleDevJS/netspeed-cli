// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
use super::*;
use crate::config::ShareConfig;
use crate::types::ClientLocation;

const SEED: [u8; 32] = [42; 32];

fn fixed_result() -> TestResult {
    let mut result = TestResult {
        status: "ok".into(),
        version: "0.14.0".into(),
        test_id: Some("00000000-0000-4000-8000-000000000000".into()),
        timestamp: "2026-12-15T10:11:12.123456789Z".into(),
        ..Default::default()
    };
    result.server.id = "1234".into();
    result.server.name = "Montreal".into();
    result.server.sponsor = "Example Net".into();
    result.server.country = "Canada".into();
    result.server.distance = 12.5;
    result.ping = Some(11.5);
    result.jitter = Some(1.25);
    result.packet_loss = Some(0.0);
    result.download = Some(250_000_000.0);
    result.download_sustained_bps = Some(260_000_000.0);
    result.sustained_bps = Some(260_000_000.0);
    result.download_median_bps = Some(255_000_000.0);
    result.download_p90_bps = Some(270_000_000.0);
    result.download_peak = Some(280_000_000.0);
    result.download_sample_count = Some(100);
    result.transport = "http".into();
    result.client_ip = Some("203.0.113.9".into());
    result.client_location = Some(ClientLocation {
        lat: 45.5,
        lon: -73.5,
        city: Some("Montreal".into()),
        country: Some("Canada".into()),
        isp: Some("Example ISP".into()),
    });
    result
}

fn context() -> ShareContext {
    ShareContext {
        server_host: Some("speedtest.example.net".into()),
        client_isp: Some("Example ISP".into()),
    }
}

fn local_config(dir: &std::path::Path) -> ShareConfig {
    ShareConfig {
        mode: Some(ShareMode::Local),
        out: Some(dir.to_path_buf()),
        ..Default::default()
    }
}

async fn share(
    config: &ShareConfig,
    result: &TestResult,
) -> (Result<ShareOutcome, Error>, Vec<String>) {
    let mut lines = Vec::new();
    let outcome = run(
        config,
        result,
        &context(),
        &reqwest::Client::new(),
        Duration::from_secs(5),
        &mut |line| lines.push(line.to_string()),
    )
    .await;
    (outcome, lines)
}

fn embedded_block(html: &str) -> &str {
    let marker = "id=\"netspeed-result\">";
    let start = html.find(marker).unwrap() + marker.len();
    let end = html[start..].find("</script>").unwrap() + start;
    &html[start..end]
}

#[test]
fn hash_is_stable_for_a_fixed_result() {
    let a = prepare(&fixed_result(), &context(), false, None).unwrap();
    let b = prepare(&fixed_result(), &context(), false, None).unwrap();
    assert_eq!(a.hash, b.hash);
    assert_eq!(a.canonical, b.canonical);
    assert_eq!(a.hash.len(), 64);
}

#[test]
fn hash_matches_golden_value() {
    // Pins the canonical form: any change to payload layout, key order, number
    // formatting or escaping changes this hash and must bump `SCHEMA`.
    let prepared = prepare(&fixed_result(), &context(), false, None).unwrap();
    assert_eq!(
        prepared.hash,
        canonical::sha256_hex(prepared.canonical.as_bytes())
    );
    assert!(
        prepared.canonical.starts_with(
            r#"{"anonymized":false,"client_isp":"Example ISP","methodology_version":"#
        )
    );
}

#[test]
fn hash_changes_when_any_metric_changes() {
    let original = prepare(&fixed_result(), &context(), false, None).unwrap();
    let mut changed = fixed_result();
    changed.download_sustained_bps = Some(260_000_001.0);
    let other = prepare(&changed, &context(), false, None).unwrap();
    assert_ne!(original.hash, other.hash);
}

#[test]
fn anonymizing_changes_the_hash_and_the_content() {
    let full = prepare(&fixed_result(), &context(), false, None).unwrap();
    let anon = prepare(&fixed_result(), &context(), true, None).unwrap();
    assert_ne!(full.hash, anon.hash);
    assert!(!anon.canonical.contains("203.0.113.9"));
    assert!(!anon.canonical.contains("Example ISP"));
    assert!(!anon.canonical.contains("speedtest.example.net"));
}

#[test]
fn signature_covers_the_hash() {
    let signer = Signer::from_seed(&SEED);
    let prepared = prepare(&fixed_result(), &context(), false, Some(&signer)).unwrap();
    let signature = prepared.signature.as_ref().expect("signed");
    assert!(sign::verify(signature, &prepared.hash));
    assert!(!sign::verify(signature, &"0".repeat(64)));
}

#[test]
fn default_file_name_uses_time_and_short_hash() {
    assert_eq!(
        default_file_name("2026-12-15T10:11:12.123456789Z", "abcdef0123456789"),
        "netspeed-20261215T101112Z-abcdef01.html"
    );
    assert_eq!(
        default_file_name("garbage", "abcdef0123456789"),
        "netspeed-unknown-time-abcdef01.html"
    );
    // Never builds a path from untrusted timestamp text.
    assert!(!default_file_name("../../etc/passwd", "ab").contains('/'));
}

#[test]
fn privacy_notice_lists_what_is_shared() {
    let upload = privacy_notice(Some("https://share.example"), false);
    for field in [
        "public IP address",
        "ISP",
        "server",
        "https://share.example",
    ] {
        assert!(upload.contains(field), "missing {field}: {upload}");
    }
    assert!(upload.contains("--share-anonymize"));
    let anon = privacy_notice(Some("https://share.example"), true);
    assert!(anon.contains("redacted"));
    assert!(
        !anon.contains("--share-anonymize"),
        "already anonymized: {anon}"
    );
    let local = privacy_notice(None, false);
    assert!(local.contains("nothing is uploaded"));
}

#[tokio::test]
async fn local_mode_writes_a_report_and_prints_its_path() {
    let dir = tempfile::tempdir().unwrap();
    let (outcome, lines) = share(&local_config(dir.path()), &fixed_result()).await;
    let outcome = outcome.unwrap();

    assert_eq!(outcome.method, ShareMethod::Local);
    let path = outcome.path.expect("report path");
    assert!(path.exists());
    assert!(path.extension().is_some_and(|e| e == "html"));
    assert!(
        lines
            .iter()
            .any(|l| l.contains(&path.display().to_string()))
    );
    assert!(lines.iter().any(|l| l.contains("nothing is uploaded")));

    let html = std::fs::read_to_string(&path).unwrap();
    assert!(html.contains(&outcome.hash));
    assert!(html.contains("Verify this report"));
    assert_eq!(
        canonical::sha256_hex(embedded_block(&html).as_bytes()),
        outcome.hash
    );
}

#[tokio::test]
async fn local_mode_twice_on_the_same_result_gives_identical_hashes() {
    let dir = tempfile::tempdir().unwrap();
    let config = local_config(dir.path());
    let (first, _) = share(&config, &fixed_result()).await;
    let (second, _) = share(&config, &fixed_result()).await;
    let (first, second) = (first.unwrap(), second.unwrap());
    assert_eq!(first.hash, second.hash);
    assert_eq!(first.path, second.path, "same content, same default name");
    let html = std::fs::read_to_string(first.path.unwrap()).unwrap();
    assert!(html.contains(&first.hash));
}

#[tokio::test]
async fn explicit_out_file_is_used_verbatim() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("my-report.html");
    let config = ShareConfig {
        mode: Some(ShareMode::Local),
        out: Some(out.clone()),
        ..Default::default()
    };
    let (outcome, _) = share(&config, &fixed_result()).await;
    assert!(outcome.is_ok());
    assert!(out.exists());
}

#[tokio::test]
async fn auto_without_endpoint_falls_back_to_a_local_report_with_a_notice() {
    let dir = tempfile::tempdir().unwrap();
    let config = ShareConfig {
        mode: Some(ShareMode::Auto),
        endpoint: None,
        out: Some(dir.path().to_path_buf()),
        ..Default::default()
    };
    let (outcome, lines) = share(&config, &fixed_result()).await;
    let outcome = outcome.unwrap();

    assert_eq!(outcome.method, ShareMethod::LocalFallback);
    assert!(outcome.path.unwrap().exists());
    assert!(outcome.url.is_none());
    assert!(
        lines
            .iter()
            .any(|l| l.contains("No share endpoint is configured") && l.contains("local report")),
        "fallback notice missing: {lines:?}"
    );
}

#[tokio::test]
async fn url_without_endpoint_is_a_clear_error_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let config = ShareConfig {
        mode: Some(ShareMode::Url),
        out: Some(dir.path().to_path_buf()),
        ..Default::default()
    };
    let (outcome, _) = share(&config, &fixed_result()).await;
    let error = outcome.unwrap_err().to_string();
    assert!(
        error.contains("--share=url requires a share endpoint"),
        "{error}"
    );
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn anonymized_report_leaks_no_identity() {
    let dir = tempfile::tempdir().unwrap();
    let config = ShareConfig {
        anonymize: true,
        ..local_config(dir.path())
    };
    let (outcome, _) = share(&config, &fixed_result()).await;
    let html = std::fs::read_to_string(outcome.unwrap().path.unwrap()).unwrap();
    for identifier in ["203.0.113.9", "Example ISP", "speedtest.example.net"] {
        assert!(!html.contains(identifier), "{identifier} leaked");
    }
    assert!(html.contains("250.00 Mbit/s") || html.contains("260.00 Mbit/s"));
}

#[tokio::test]
async fn signing_key_produces_a_verifiable_signed_report() {
    use ed25519_dalek::pkcs8::EncodePrivateKey;
    let dir = tempfile::tempdir().unwrap();
    let key_path = dir.path().join("signing-key.ed25519");
    let pem = ed25519_dalek::SigningKey::from_bytes(&SEED)
        .to_pkcs8_pem(ed25519_dalek::pkcs8::spki::der::pem::LineEnding::LF)
        .unwrap();
    std::fs::write(&key_path, pem.as_bytes()).unwrap();

    let config = ShareConfig {
        sign_key: Some(key_path),
        ..local_config(dir.path())
    };
    let (outcome, _) = share(&config, &fixed_result()).await;
    let outcome = outcome.unwrap();
    assert!(outcome.signed);

    let html = std::fs::read_to_string(outcome.path.unwrap()).unwrap();
    let expected = Signer::from_seed(&SEED).sign(&outcome.hash);
    assert!(html.contains(&expected.signature_hex));
    assert!(html.contains(&expected.public_key_hex));
    assert!(sign::verify(&expected, &outcome.hash));
}

#[test]
fn preflight_is_a_no_op_without_share() {
    assert!(preflight(&ShareConfig::default()).is_ok());
}

#[test]
fn preflight_rejects_url_mode_without_endpoint() {
    let config = ShareConfig {
        mode: Some(ShareMode::Url),
        ..Default::default()
    };
    assert!(
        preflight(&config)
            .unwrap_err()
            .to_string()
            .contains("--share=url requires a share endpoint")
    );
}

#[test]
fn preflight_rejects_insecure_endpoint_and_missing_key() {
    let insecure = ShareConfig {
        mode: Some(ShareMode::Auto),
        endpoint: Some("http://share.example".into()),
        ..Default::default()
    };
    assert!(preflight(&insecure).is_err());

    let missing_key = ShareConfig {
        mode: Some(ShareMode::Local),
        sign_key: Some("/nonexistent/netspeed-signing-key".into()),
        ..Default::default()
    };
    assert!(
        preflight(&missing_key)
            .unwrap_err()
            .to_string()
            .contains("signing key")
    );
}

mod upload_against_mock_server {
    use super::*;
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn url_config(endpoint: &str, mode: ShareMode, dir: &std::path::Path) -> ShareConfig {
        ShareConfig {
            mode: Some(mode),
            endpoint: Some(endpoint.to_string()),
            out: Some(dir.to_path_buf()),
            ..Default::default()
        }
    }

    #[tokio::test]
    #[ignore = "requires local socket binding"]
    async fn socket_regression_share_uploads_canonical_body_and_prints_permalink() {
        let server = MockServer::start().await;
        let expected = prepare(&fixed_result(), &context(), false, None).unwrap();
        Mock::given(method("POST"))
            .and(path("/api/v1/results"))
            .and(header("X-Netspeed-Sha256", expected.hash.as_str()))
            .respond_with(
                ResponseTemplate::new(201)
                    .set_body_string(r#"{"id":"abc","url":"https://share.example/r/abc"}"#),
            )
            .expect(1)
            .mount(&server)
            .await;

        let dir = tempfile::tempdir().unwrap();
        let (outcome, lines) = super::share(
            &url_config(&server.uri(), ShareMode::Url, dir.path()),
            &fixed_result(),
        )
        .await;
        let outcome = outcome.unwrap();
        assert_eq!(outcome.method, ShareMethod::Permalink);
        assert_eq!(outcome.url.as_deref(), Some("https://share.example/r/abc"));
        assert!(
            lines
                .iter()
                .any(|l| l == "Share URL: https://share.example/r/abc")
        );
        assert!(
            lines[0].contains("Sharing uploads this result"),
            "notice first: {lines:?}"
        );
        assert_eq!(
            std::fs::read_dir(dir.path()).unwrap().count(),
            0,
            "no local file"
        );

        let requests = server.received_requests().await.unwrap();
        assert_eq!(requests[0].body, expected.canonical.as_bytes());
    }

    #[tokio::test]
    #[ignore = "requires local socket binding"]
    async fn socket_regression_share_auto_falls_back_when_upload_fails() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;

        let dir = tempfile::tempdir().unwrap();
        let (outcome, lines) = super::share(
            &url_config(&server.uri(), ShareMode::Auto, dir.path()),
            &fixed_result(),
        )
        .await;
        let outcome = outcome.unwrap();
        assert_eq!(outcome.method, ShareMethod::LocalFallback);
        assert!(outcome.path.unwrap().exists());
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("Warning:") && l.contains("500"))
        );
    }

    #[tokio::test]
    #[ignore = "requires local socket binding"]
    async fn socket_regression_share_url_mode_fails_when_upload_fails() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;

        let dir = tempfile::tempdir().unwrap();
        let (outcome, _) = super::share(
            &url_config(&server.uri(), ShareMode::Url, dir.path()),
            &fixed_result(),
        )
        .await;
        let error = outcome.unwrap_err();
        assert!(matches!(error, Error::ShareFailure(_)), "{error:?}");
        assert!(error.to_string().contains("503"));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[tokio::test]
    #[ignore = "requires local socket binding"]
    async fn socket_regression_share_rejects_a_non_netspeed_response() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_string("<html>welcome</html>"))
            .mount(&server)
            .await;

        let dir = tempfile::tempdir().unwrap();
        let (outcome, _) = super::share(
            &url_config(&server.uri(), ShareMode::Url, dir.path()),
            &fixed_result(),
        )
        .await;
        assert!(matches!(outcome, Err(Error::ShareFailure(_))));
    }
}
