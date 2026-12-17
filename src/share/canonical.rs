// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Canonical JSON serialization and content hashing for shared results.
//!
//! The canonical form is what gets hashed, signed, uploaded and embedded in the
//! HTML report. Verifiers hash the bytes they find in the report; they never
//! need to re-canonicalize. The rules exist so the same result always produces
//! the same bytes:
//!
//! - UTF-8 JSON with no insignificant whitespace.
//! - Object keys sorted by Unicode code point, at every depth.
//! - Numbers exactly as `serde_json` prints them (shortest round-trip form).
//! - `"`, `\`, and control characters escaped as JSON requires; in addition
//!   `<`, `>`, `&`, U+2028 and U+2029 are written as `\uXXXX`, so the text is
//!   safe inside an HTML `<script>` block without changing its JSON meaning.

use serde_json::Value;
use sha2::{Digest, Sha256};

/// Serialize a JSON value in canonical form.
#[must_use]
pub fn canonical_json(value: &Value) -> String {
    let mut out = String::new();
    write_value(value, &mut out);
    out
}

/// Lowercase hexadecimal SHA-256 digest of `bytes`.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// Lowercase hexadecimal encoding.
#[must_use]
pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn write_value(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(n) => out.push_str(&n.to_string()),
        Value::String(s) => write_string(s, out),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_value(item, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_unstable();
            out.push('{');
            for (i, key) in keys.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_string(key, out);
                out.push(':');
                write_value(&map[key.as_str()], out);
            }
            out.push('}');
        }
    }
}

fn write_string(s: &str, out: &mut String) {
    use std::fmt::Write as _;
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || matches!(c, '<' | '>' | '&' | '\u{2028}' | '\u{2029}') => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keys_are_sorted_at_every_depth() {
        let value = json!({"b": 1, "a": {"z": true, "m": [3, {"y": null, "x": 1.5}]}});
        assert_eq!(
            canonical_json(&value),
            r#"{"a":{"m":[3,{"x":1.5,"y":null}],"z":true},"b":1}"#
        );
    }

    #[test]
    fn key_order_in_the_source_does_not_matter() {
        let a: Value = serde_json::from_str(r#"{"x":1,"y":2,"z":{"b":1,"a":2}}"#).unwrap();
        let b: Value = serde_json::from_str(r#"{"z":{"a":2,"b":1},"y":2,"x":1}"#).unwrap();
        assert_eq!(canonical_json(&a), canonical_json(&b));
    }

    #[test]
    fn html_significant_characters_are_escaped_as_json_unicode() {
        let value = json!({"name": "</script><b>&\u{2028}"});
        let text = canonical_json(&value);
        assert!(!text.contains('<') && !text.contains('>') && !text.contains('&'));
        assert!(!text.contains('\u{2028}'));
        // Still valid JSON that decodes to the original value.
        assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), value);
    }

    #[test]
    fn control_quote_and_backslash_are_escaped() {
        let value = json!("a\"b\\c\nd\u{1}");
        assert_eq!(canonical_json(&value), r#""a\"b\\c\nd\u0001""#);
    }

    #[test]
    fn sha256_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn hex_is_lowercase_and_zero_padded() {
        assert_eq!(hex(&[0x00, 0x0f, 0xab, 0xff]), "000fabff");
    }
}
