// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Self-contained HTML report for a shared result.
//!
//! The file has no external assets and no scripts. The canonical payload is
//! embedded verbatim on a single line inside a non-executable
//! `<script type="application/json">` block, so anyone can hash exactly what
//! the report claims to contain.

use serde_json::Value;

use super::sign::SignatureInfo;
use crate::methodology::METHODOLOGY_URL;

/// Element id of the embedded payload block.
pub const PAYLOAD_ELEMENT_ID: &str = "netspeed-result";

/// Render the report.
///
/// `canonical` must be the canonical JSON of `payload`, and `hash` its SHA-256.
#[must_use]
pub fn render_html(
    payload: &Value,
    canonical: &str,
    hash: &str,
    signature: Option<&SignatureInfo>,
) -> String {
    let timestamp = text(payload, &["result", "timestamp"]).unwrap_or_else(|| "unknown".into());
    let cli_version = text(payload, &["netspeed_cli_version"]).unwrap_or_else(|| "unknown".into());
    let methodology = text(payload, &["methodology_version"]).unwrap_or_else(|| "unknown".into());
    let anonymized = payload["anonymized"].as_bool().unwrap_or(false);
    let short_hash = &hash[..hash.len().min(12)];

    let mut html = String::with_capacity(8 * 1024 + canonical.len());
    html.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    html.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    // The report needs no network access and no script execution.
    html.push_str(
        "<meta http-equiv=\"Content-Security-Policy\" \
         content=\"default-src 'none'; style-src 'unsafe-inline'\">\n",
    );
    html.push_str(&format!(
        "<title>netspeed-cli result {}</title>\n",
        escape(short_hash)
    ));
    html.push_str(STYLE);
    html.push_str("</head>\n<body>\n<main>\n");
    html.push_str("<h1>netspeed-cli result</h1>\n");
    html.push_str(&format!(
        "<p class=\"meta\">Measured {} UTC &middot; netspeed-cli {} &middot; \
         <a href=\"{}\">methodology v{}</a>{}</p>\n",
        escape(&timestamp),
        escape(&cli_version),
        escape(METHODOLOGY_URL),
        escape(&methodology),
        if anonymized {
            " &middot; <strong>anonymized</strong>"
        } else {
            ""
        },
    ));

    html.push_str(&transfer_table(payload, "Download", "download"));
    html.push_str(&transfer_table(payload, "Upload", "upload"));
    html.push_str(&latency_table(payload));
    html.push_str(&endpoint_table(payload));
    html.push_str(&integrity_section(hash, signature));

    html.push_str(
        "<p class=\"note\">Measurements describe one short test from one vantage point. \
         Grades and ratings are heuristic interpretations for the selected profile and are \
         not provider-certified. netspeed-cli is not affiliated with or certified by Ookla.</p>\n",
    );
    html.push_str("</main>\n");
    // Single line, exact canonical bytes: what the hash covers.
    html.push_str(&format!(
        "<script type=\"application/json\" id=\"{PAYLOAD_ELEMENT_ID}\">{canonical}</script>\n"
    ));
    html.push_str("</body>\n</html>\n");
    html
}

const STYLE: &str = "<style>\n\
body{font:16px/1.5 system-ui,sans-serif;margin:0;background:#f6f7f9;color:#1b1f24}\n\
main{max-width:46rem;margin:0 auto;padding:1.5rem}\n\
h1{margin:0 0 .25rem}h2{font-size:1.05rem;margin:1.75rem 0 .5rem}\n\
table{border-collapse:collapse;width:100%;background:#fff}\n\
th,td{text-align:left;padding:.4rem .6rem;border:1px solid #d6dae0}\n\
th{width:45%;font-weight:600;background:#eef0f3}\n\
code,pre{font:.85rem ui-monospace,monospace;word-break:break-all;white-space:pre-wrap}\n\
pre{background:#fff;border:1px solid #d6dae0;padding:.75rem;overflow-x:auto}\n\
.meta,.note{color:#4a5260}.note{margin-top:2rem;font-size:.9rem}\n\
</style>\n";

fn transfer_table(payload: &Value, title: &str, prefix: &str) -> String {
    let key = |suffix: &str| format!("{prefix}_{suffix}");
    let rows = [
        ("Sustained", mbps(payload, &key("sustained_bps"))),
        ("Median", mbps(payload, &key("median_bps"))),
        ("P90", mbps(payload, &key("p90_bps"))),
        ("Peak", mbps(payload, &key("peak"))),
        ("Average", mbps(payload, &key("avg_bps"))),
        ("Samples", int(payload, &key("sample_count"))),
        ("Confidence", string(payload, &key("confidence"))),
        ("Ended because", string(payload, &key("termination_reason"))),
    ];
    table(title, &rows)
}

fn latency_table(payload: &Value) -> String {
    let rows = [
        ("Ping (mean)", ms(payload, "ping")),
        ("Jitter", ms(payload, "jitter")),
        ("Packet loss", percent(payload, "packet_loss")),
        ("Latency under download", ms(payload, "latency_download")),
        ("Latency under upload", ms(payload, "latency_upload")),
    ];
    table("Latency", &rows)
}

fn endpoint_table(payload: &Value) -> String {
    let location = {
        let city = text(payload, &["result", "client_location", "city"]);
        let country = text(payload, &["result", "client_location", "country"]);
        match (city, country) {
            (Some(c), Some(k)) => Some(format!("{c}, {k}")),
            (Some(v), None) | (None, Some(v)) => Some(v),
            (None, None) => None,
        }
    };
    let anonymized = payload["anonymized"].as_bool().unwrap_or(false);
    let redacted = || Some("redacted".to_string());
    let distance = payload["result"]["server"]["distance"]
        .as_f64()
        .map(|d| format!("{d:.0} km"));

    let rows = [
        ("Transport", text(payload, &["result", "transport"])),
        ("Server ID", text(payload, &["result", "server", "id"])),
        ("Server name", text(payload, &["result", "server", "name"])),
        (
            "Server sponsor",
            text(payload, &["result", "server", "sponsor"]),
        ),
        (
            "Server country",
            text(payload, &["result", "server", "country"]),
        ),
        (
            "Server host",
            text(payload, &["server_host"]).or_else(|| anonymized.then(redacted).flatten()),
        ),
        (
            "Server distance",
            distance.or_else(|| anonymized.then(redacted).flatten()),
        ),
        (
            "Client IP",
            text(payload, &["result", "client_ip"]).or_else(|| anonymized.then(redacted).flatten()),
        ),
        (
            "Client ISP",
            text(payload, &["client_isp"]).or_else(|| anonymized.then(redacted).flatten()),
        ),
        (
            "Client location",
            location.or_else(|| anonymized.then(redacted).flatten()),
        ),
    ];
    table("Server and client", &rows)
}

fn integrity_section(hash: &str, signature: Option<&SignatureInfo>) -> String {
    let mut out = String::from("<h2>Integrity</h2>\n<table>\n");
    out.push_str(&format!(
        "<tr><th>SHA-256 of embedded result</th><td><code id=\"netspeed-sha256\">{}</code></td></tr>\n",
        escape(hash)
    ));
    match signature {
        Some(sig) => {
            out.push_str(&format!(
                "<tr><th>Signature ({})</th><td><code>{}</code></td></tr>\n",
                escape(sig.algorithm),
                escape(&sig.signature_hex)
            ));
            out.push_str(&format!(
                "<tr><th>Signer public key</th><td><code>{}</code></td></tr>\n",
                escape(&sig.public_key_hex)
            ));
        }
        None => out.push_str(
            "<tr><th>Signature</th><td>Not signed. The hash detects accidental changes only; \
             anyone can recompute a hash after editing a report.</td></tr>\n",
        ),
    }
    out.push_str("</table>\n<h2>Verify this report</h2>\n<ol>\n");
    out.push_str(
        "<li>Extract the embedded result and hash it. It must equal the SHA-256 above:\
         <pre>sed -n 's/.*id=&quot;netspeed-result&quot;&gt;\\(.*\\)&lt;\\/script&gt;.*/\\1/p' report.html \\\n  \
         | tr -d '\\n' | shasum -a 256</pre></li>\n",
    );
    if signature.is_some() {
        out.push_str(
            "<li>Only a signature proves who produced the report. Compare the signer public \
             key with a key the signer published through a channel you trust, then verify \
             (OpenSSL 3):\
             <pre>printf '%s' HASH &gt; hash.txt\n\
             printf '%s' SIGNATURE_HEX | xxd -r -p &gt; sig.bin\n\
             printf '302a300506032b6570032100%s' PUBLIC_KEY_HEX | xxd -r -p \\\n  \
             | openssl pkey -pubin -inform DER -out signer.pub\n\
             openssl pkeyutl -verify -pubin -inkey signer.pub -rawin -in hash.txt -sigfile sig.bin</pre>\
             Replace HASH, SIGNATURE_HEX and PUBLIC_KEY_HEX with the values above.</li>\n",
        );
    }
    out.push_str(&format!(
        "<li>See the <a href=\"{}\">measurement methodology</a> for how each value is defined.</li>\n</ol>\n",
        escape(METHODOLOGY_URL)
    ));
    out
}

fn table(title: &str, rows: &[(&str, Option<String>)]) -> String {
    let mut out = format!("<h2>{}</h2>\n<table>\n", escape(title));
    for (label, value) in rows {
        out.push_str(&format!(
            "<tr><th>{}</th><td>{}</td></tr>\n",
            escape(label),
            escape(value.as_deref().unwrap_or("not measured"))
        ));
    }
    out.push_str("</table>\n");
    out
}

fn lookup<'a>(payload: &'a Value, path: &[&str]) -> Option<&'a Value> {
    let mut current = payload;
    for key in path {
        current = current.get(*key)?;
    }
    (!current.is_null()).then_some(current)
}

/// Untrusted text from the payload: strip terminal and bidi control characters.
fn text(payload: &Value, path: &[&str]) -> Option<String> {
    lookup(payload, path)?
        .as_str()
        .map(|s| crate::terminal::sanitize_display_text(s, 120))
}

fn string(payload: &Value, key: &str) -> Option<String> {
    text(payload, &["result", key])
}

fn int(payload: &Value, key: &str) -> Option<String> {
    lookup(payload, &["result", key])?
        .as_u64()
        .map(|n| n.to_string())
}

fn number(payload: &Value, key: &str) -> Option<f64> {
    lookup(payload, &["result", key])?
        .as_f64()
        .filter(|n| n.is_finite())
}

fn mbps(payload: &Value, key: &str) -> Option<String> {
    number(payload, key).map(|bps| format!("{:.2} Mbit/s", bps / 1_000_000.0))
}

fn ms(payload: &Value, key: &str) -> Option<String> {
    number(payload, key).map(|v| format!("{v:.1} ms"))
}

fn percent(payload: &Value, key: &str) -> Option<String> {
    number(payload, key).map(|v| format!("{v:.1}%"))
}

/// Escape text for HTML element content and attribute values.
#[must_use]
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::share::canonical::{canonical_json, sha256_hex};
    use crate::share::payload::{ShareContext, build_payload};
    use crate::types::TestResult;

    fn render(result: &TestResult, anonymize: bool, signature: Option<&SignatureInfo>) -> String {
        let context = ShareContext {
            server_host: Some("host.example".into()),
            client_isp: Some("Example ISP".into()),
        };
        let payload = build_payload(result, &context, anonymize).unwrap();
        let canonical = canonical_json(&payload);
        let hash = sha256_hex(canonical.as_bytes());
        render_html(&payload, &canonical, &hash, signature)
    }

    fn sample() -> TestResult {
        let mut result = TestResult {
            version: "0.14.0".into(),
            timestamp: "2026-12-15T10:11:12Z".into(),
            download_sustained_bps: Some(940_000_000.0),
            download_sample_count: Some(120),
            ping: Some(12.34),
            ..Default::default()
        };
        result.server.sponsor = "Acme".into();
        result
    }

    fn embedded(html: &str) -> &str {
        let start = html.find("id=\"netspeed-result\">").unwrap() + "id=\"netspeed-result\">".len();
        let end = html[start..].find("</script>").unwrap() + start;
        &html[start..end]
    }

    #[test]
    fn embedded_block_hashes_to_the_displayed_hash() {
        let html = render(&sample(), false, None);
        let hash = sha256_hex(embedded(&html).as_bytes());
        assert!(html.contains(&format!("<code id=\"netspeed-sha256\">{hash}</code>")));
    }

    #[test]
    fn report_shows_metrics_and_methodology() {
        let html = render(&sample(), false, None);
        assert!(html.contains("940.00 Mbit/s"));
        assert!(html.contains("12.3 ms"));
        assert!(html.contains(&format!(
            "methodology v{}",
            crate::methodology::METHODOLOGY_VERSION
        )));
        assert!(html.contains("Verify this report"));
        assert!(html.contains("Not signed"));
    }

    #[test]
    fn report_is_self_contained() {
        let html = render(&sample(), false, None);
        assert!(!html.contains("src=\""));
        assert!(!html.contains("<link"));
        assert!(!html.contains("<script src"));
        assert!(html.contains("default-src 'none'"));
        // The only <script> is the inert JSON block.
        assert_eq!(html.matches("<script").count(), 1);
        assert!(html.contains("type=\"application/json\""));
    }

    #[test]
    fn signed_report_shows_signature_and_key() {
        let signer = crate::share::sign::Signer::from_seed(&[1; 32]);
        let context = ShareContext::default();
        let payload = build_payload(&sample(), &context, false).unwrap();
        let canonical = canonical_json(&payload);
        let hash = sha256_hex(canonical.as_bytes());
        let info = signer.sign(&hash);
        let html = render_html(&payload, &canonical, &hash, Some(&info));
        assert!(html.contains(&info.signature_hex));
        assert!(html.contains(&info.public_key_hex));
        assert!(html.contains("openssl pkeyutl -verify"));
        assert!(!html.contains("Not signed"));
    }

    #[test]
    fn hostile_server_names_cannot_inject_markup() {
        let mut result = sample();
        result.server.sponsor = "<img src=x onerror=alert(1)>\u{1b}[31m".into();
        result.server.name = "</script><script>alert(2)</script>".into();
        let html = render(&result, false, None);
        assert!(!html.contains("<img src=x"));
        assert!(!html.contains("<script>alert"));
        assert!(!html.contains('\u{1b}'));
        assert_eq!(html.matches("<script").count(), 1);
        // The payload block still decodes to the hostile value, harmlessly.
        let payload: Value = serde_json::from_str(embedded(&html)).unwrap();
        assert_eq!(
            payload["result"]["server"]["name"],
            "</script><script>alert(2)</script>"
        );
    }

    #[test]
    fn anonymized_report_redacts_identity_everywhere() {
        let mut result = sample();
        result.client_ip = Some("203.0.113.9".into());
        let html = render(&result, true, None);
        for identifier in ["203.0.113.9", "Example ISP", "host.example"] {
            assert!(!html.contains(identifier), "{identifier} leaked");
        }
        assert!(html.contains("redacted"));
        assert!(html.contains("<strong>anonymized</strong>"));
    }

    #[test]
    fn escape_handles_all_html_specials() {
        assert_eq!(
            escape("<a href=\"x\">&'"),
            "&lt;a href=&quot;x&quot;&gt;&amp;&#39;"
        );
    }
}
