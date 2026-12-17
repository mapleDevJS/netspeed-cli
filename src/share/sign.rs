// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Optional Ed25519 signature over a result's content hash.
//!
//! Scheme (documented for verifiers in `docs/SHARE_SERVER.md`):
//!
//! - `hash` is the lowercase hex SHA-256 of the canonical payload bytes.
//! - The signed message is the 64 ASCII bytes of that hex string.
//! - The signature is Ed25519 (RFC 8032, pure), hex encoded, 64 bytes.
//! - The public key is the raw 32-byte Ed25519 key, hex encoded.
//!
//! Signing keys are PKCS#8 PEM files, as produced by
//! `openssl genpkey -algorithm ed25519`.

use std::path::Path;

use ed25519_dalek::pkcs8::KeypairBytes;
use ed25519_dalek::{Signature, Signer as _, SigningKey, VerifyingKey};

use super::canonical::hex;
use crate::error::Error;

/// Signature algorithm identifier written to reports and upload headers.
pub const ALGORITHM: &str = "ed25519";

/// A private key file is a few hundred bytes; refuse anything much larger.
const MAX_KEY_FILE_BYTES: u64 = 16 * 1024;

/// A signature together with the public key that verifies it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignatureInfo {
    /// Signature algorithm, always [`ALGORITHM`].
    pub algorithm: &'static str,
    /// Hex-encoded 64-byte signature.
    pub signature_hex: String,
    /// Hex-encoded raw 32-byte public key.
    pub public_key_hex: String,
}

/// Signing key loaded from disk.
pub struct Signer {
    key: SigningKey,
}

impl std::fmt::Debug for Signer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never print key material.
        f.debug_struct("Signer")
            .field("public_key", &hex(&self.key.verifying_key().to_bytes()))
            .finish_non_exhaustive()
    }
}

impl Signer {
    /// Load an Ed25519 PKCS#8 PEM private key from `path`.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read, is unreasonably large, or
    /// is not an Ed25519 PKCS#8 PEM key. The message never includes key bytes.
    pub fn load(path: &Path) -> Result<Self, Error> {
        let metadata = std::fs::metadata(path).map_err(|e| {
            Error::with_source(
                format!("Cannot read share signing key {}", path.display()),
                e,
            )
        })?;
        if metadata.len() > MAX_KEY_FILE_BYTES {
            return Err(Error::context(format!(
                "Share signing key {} is too large to be an Ed25519 key",
                path.display()
            )));
        }
        let text = std::fs::read_to_string(path).map_err(|e| {
            Error::with_source(
                format!("Cannot read share signing key {}", path.display()),
                e,
            )
        })?;
        Self::from_pem(&text).map_err(|_| {
            Error::context(format!(
                "Share signing key {} is not an Ed25519 PKCS#8 PEM private key \
                 (create one with: openssl genpkey -algorithm ed25519 -out signing-key.pem)",
                path.display()
            ))
        })
    }

    /// Parse an Ed25519 PKCS#8 PEM private key.
    ///
    /// # Errors
    ///
    /// Returns an error if `pem` is not a valid Ed25519 PKCS#8 key.
    pub fn from_pem(pem: &str) -> Result<Self, Error> {
        let keypair: KeypairBytes = pem
            .parse()
            .map_err(|e| Error::context(format!("invalid PKCS#8 PEM: {e}")))?;
        let key = SigningKey::try_from(&keypair)
            .map_err(|e| Error::context(format!("invalid Ed25519 key: {e}")))?;
        Ok(Self { key })
    }

    /// Build a signer from a raw 32-byte seed (used by tests).
    #[must_use]
    pub fn from_seed(seed: &[u8; 32]) -> Self {
        Self {
            key: SigningKey::from_bytes(seed),
        }
    }

    /// Sign the lowercase-hex content hash.
    #[must_use]
    pub fn sign(&self, hash_hex: &str) -> SignatureInfo {
        let signature = self.key.sign(hash_hex.as_bytes());
        SignatureInfo {
            algorithm: ALGORITHM,
            signature_hex: hex(&signature.to_bytes()),
            public_key_hex: hex(&self.key.verifying_key().to_bytes()),
        }
    }
}

/// Verify `info` against `hash_hex`. Returns `false` for any malformed input.
#[must_use]
pub fn verify(info: &SignatureInfo, hash_hex: &str) -> bool {
    let (Some(public), Some(signature)) = (
        decode_hex::<32>(&info.public_key_hex),
        decode_hex::<64>(&info.signature_hex),
    ) else {
        return false;
    };
    let Ok(key) = VerifyingKey::from_bytes(&public) else {
        return false;
    };
    key.verify_strict(hash_hex.as_bytes(), &Signature::from_bytes(&signature))
        .is_ok()
}

fn decode_hex<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != N * 2 || !text.is_ascii() {
        return None;
    }
    let mut out = [0u8; N];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn signature_round_trips() {
        let signer = Signer::from_seed(&[7; 32]);
        let info = signer.sign(HASH);
        assert_eq!(info.algorithm, "ed25519");
        assert_eq!(info.signature_hex.len(), 128);
        assert_eq!(info.public_key_hex.len(), 64);
        assert!(verify(&info, HASH));
    }

    #[test]
    fn signing_is_deterministic() {
        let signer = Signer::from_seed(&[7; 32]);
        assert_eq!(signer.sign(HASH), signer.sign(HASH));
    }

    #[test]
    fn wrong_hash_or_tampered_signature_fails() {
        let signer = Signer::from_seed(&[7; 32]);
        let info = signer.sign(HASH);
        assert!(!verify(&info, &HASH.replace('b', "c")));

        let mut tampered = info.clone();
        tampered.signature_hex.replace_range(0..2, "00");
        assert!(!verify(&tampered, HASH));
    }

    #[test]
    fn different_key_does_not_verify() {
        let info = Signer::from_seed(&[7; 32]).sign(HASH);
        let other = Signer::from_seed(&[8; 32]).sign(HASH);
        let mixed = SignatureInfo {
            public_key_hex: other.public_key_hex,
            ..info
        };
        assert!(!verify(&mixed, HASH));
    }

    #[test]
    fn malformed_hex_is_rejected_without_panicking() {
        let bad = SignatureInfo {
            algorithm: ALGORITHM,
            signature_hex: "zz".repeat(64),
            public_key_hex: "é".repeat(32),
        };
        assert!(!verify(&bad, HASH));
    }

    #[test]
    fn pem_key_loads_and_matches_seed() {
        use ed25519_dalek::pkcs8::EncodePrivateKey;
        let key = SigningKey::from_bytes(&[9; 32]);
        let pem = key
            .to_pkcs8_pem(ed25519_dalek::pkcs8::spki::der::pem::LineEnding::LF)
            .unwrap();
        let loaded = Signer::from_pem(pem.as_str()).unwrap();
        assert_eq!(
            loaded.sign(HASH),
            Signer::from_seed(&[9; 32]).sign(HASH),
            "PEM round trip must keep the same key"
        );
    }

    #[test]
    fn garbage_pem_is_rejected() {
        assert!(Signer::from_pem("not a key").is_err());
    }

    #[test]
    fn debug_output_never_contains_secret_material() {
        let text = format!("{:?}", Signer::from_seed(&[7; 32]));
        assert!(text.contains("public_key"));
        assert!(!text.contains("0707070707"));
    }

    #[test]
    fn load_reports_missing_file_without_key_content() {
        let err = Signer::load(Path::new("/nonexistent/netspeed-signing-key")).unwrap_err();
        assert!(err.to_string().contains("Cannot read share signing key"));
    }

    #[test]
    fn load_reads_a_key_file() {
        use ed25519_dalek::pkcs8::EncodePrivateKey;
        let dir = tempfile::tempdir().unwrap();
        // Not named *.pem: some environments deny reads of key-like file names.
        let path = dir.path().join("signing-key.ed25519");
        let pem = SigningKey::from_bytes(&[3; 32])
            .to_pkcs8_pem(ed25519_dalek::pkcs8::spki::der::pem::LineEnding::LF)
            .unwrap();
        std::fs::write(&path, pem.as_bytes()).unwrap();
        let signer = Signer::load(&path).unwrap();
        assert_eq!(signer.sign(HASH), Signer::from_seed(&[3; 32]).sign(HASH));
    }
}
