# Security Audit Report

This document provides a comprehensive security audit framework for netspeed-cli. It documents the threat model, attack surface, existing security controls, and testing procedures.

## Threat Model

### Assumptions

1. **Network Communication**: All network traffic is untrusted. The CLI communicates exclusively with speedtest.net infrastructure.
2. **Local File System**: The system running the CLI is trusted. A local attacker would have full access to the tool's data.
3. **No Sensitive Data**: The tool does not store secrets, API keys, or credentials.
4. **User Environment**: The CLI runs in a standard terminal environment with user-level permissions.

### Assets to Protect

| Asset | Classification | Protection Required |
|-------|---------------|---------------------|
| Test results history | PII (IP addresses) | File permissions, no transmission |
| Config file | User preference | File permissions |
| TLS configuration | Security-critical | Certificate validation |
| Network traffic | Security-critical | TLS encryption |

### Attack Surface

#### Network Attack Vectors

1. **Man-in-the-Middle (MITM)**: An attacker intercepting traffic to speedtest.net servers.
2. **DNS Spoofing**: An attacker redirecting traffic to a malicious server.
3. **TLS Downgrade**: An attacker forcing a weaker TLS version.
4. **Certificate Forgery**: An attacker presenting a forged certificate.

#### Input Attack Vectors

1. **Server URL Injection**: Malicious server URLs from the speedtest.net XML feed.
2. **Config File Injection**: Malicious configuration values.
3. **CLI Argument Injection**: Malicious command-line arguments.

#### Output Attack Vectors

1. **Log Injection**: Malicious data in logs (if stdout is parsed by other tools).
2. **JSON/CSV Injection**: Malicious data in machine-readable output.

## Security Controls

### Transport Layer Security

| Control | Implementation | Status |
|---------|---------------|--------|
| TLS 1.3 support | `rustls` v0.23 | ✅ Implemented |
| TLS 1.2 support | `rustls` v0.23 | ✅ Implemented |
| Domain-restricted TLS | `DomainRestrictedVerifier` wrapper around rustls webpki validation | ✅ Implemented |
| Custom CA support | `--ca-cert` flag | ✅ Implemented |
| Root CA trust store | `webpki-roots` | ✅ Implemented |

### Input Validation

| Control | Implementation | Status |
|---------|---------------|--------|
| Server URL normalization | `endpoints.rs` | ✅ Implemented |
| IP address validation | `common::is_valid_ipv4()` | ✅ Implemented |
| Config file validation | `config.rs::validate_config()` | ✅ Implemented |
| CSV delimiter validation | `config.rs::validate_csv_delimiter_config()` | ✅ Implemented |

### File System Security

| Control | Implementation | Status |
|---------|---------------|--------|
| History file permissions | `0o600` (Unix only) | ✅ Implemented |
| Atomic file writes | Temp file + rename | ✅ Implemented |
| Backup rotation | `.bak` and `.corrupt` files | ✅ Implemented |

### Dependency Security

| Control | Implementation | Status |
|---------|---------------|--------|
| Dependency audit | `cargo-deny` in CI | ✅ Implemented |
| License audit | `cargo-deny` in CI | ✅ Implemented |
| Advisory database | RUSTSEC | ✅ Configured |
| Lock file committed | `Cargo.lock` | ✅ Required |

### Build and code hardening

- **No unsafe in production paths by default.** `[lints.rust] unsafe_code = "deny"` in
  `Cargo.toml` makes every `unsafe` block fail the build unless it opts in with
  `#[allow(unsafe_code)]` and a `SAFETY` comment. Current opt-ins: `ttyname_r` in
  `src/live.rs` (terminal detection), `set_var` at start-up in `src/main.rs` (before any thread
  exists), and test-only code (`src/live.rs` and `src/progress.rs` tests, `tests/pty_lifecycle_test.rs`).
- **Reproducible inputs.** `Cargo.lock` is committed and every gate command uses `--locked`;
  `cargo deny` and `cargo audit` check advisories, licenses and sources.
- **Compiler defaults relied on.** Rust's bounds checking, and the platform linker defaults
  (position-independent executables on macOS; PIE and full RELRO are rustc's defaults on Linux
  targets). The shipped Linux binary has not been inspected with a tool such as `checksec`.
- **Not enabled, not evaluated.** `overflow-checks = true` and `panic = "abort"` in
  `[profile.release]` have not been measured against the benchmark suite and are not set.

## Testing Procedures

### Static Analysis

```bash
# Run clippy with all lints enabled
cargo clippy --all-targets --all-features -- -D warnings

# Check formatting
cargo fmt -- --check

# Check for unsafe code
cargo geiger

# Check for dependency updates
cargo outdated
```

### Security Testing

```bash
# Run cargo-deny security audit
cargo deny check

# Check for vulnerabilities
cargo audit

# Check for unmaintained dependencies
cargo audit --fetch-index
```

### Fuzz Testing

The `fuzz/` directory is **not functional** and is not run in CI or before releases: it calls
`parse_ip_from_xml`, which is private to `src/http.rs`, it has no `fuzz_targets/` layout, and the
source has syntax errors. The `cargo fuzz run` targets formerly listed here do not exist. Fixing it
needs `cargo-fuzz` and a nightly toolchain, and the parsing functions must be exposed to the fuzz crate.

### Integration Testing

```bash
# Run all integration tests
cargo test --test integration_test

# Run mock network tests
cargo test --test mock_network_test -- --ignored --nocapture

# Run socket-binding tests
cargo test --test e2e_test -- --ignored --nocapture
```

## Known Security Considerations

### Domain-restricted TLS (`--restrict-tls-domains`; legacy alias `--pin-certs`)

The option implements domain-restricted TLS, not certificate or public-key pinning. This means:

- ✅ Only TLS connections to `speedtest.net`/`*.speedtest.net` and `ookla.com`/`*.ookla.com` are allowed
- ✅ The normal rustls/webpki certificate chain, validity, and hostname checks still run
- ✅ The custom verifier delegates TLS signature verification to rustls
- ⚠️ It does not pin SPKI/certificate hashes because speedtest.net server certificates are operationally rotated
- ⚠️ It only restricts TLS connections; plain HTTP endpoints are not restricted by this option

If stable SPKI pins become available, add them only after normal webpki verification succeeds.

### No TLS Certificate Revocation

The current implementation does not check certificate revocation lists (CRL) or use OCSP stapling. This is a known limitation for a CLI tool where:
- Certificate lifetime is typically short
- CRL distribution points may not be accessible
- Speedtest.net infrastructure uses certificates from major CAs

### History File Contains IP Addresses

History stores the client's IP address and approximate location. Users should be aware:
- History files are created with `0o600` permissions on Unix
- Discovery requests go to speedtest.net; measurement traffic goes to the selected speedtest servers, which may be operated by third parties
- Users can disable history saving by using JSON, JSONL, or CSV output; the library API does not persist history

## Vulnerability Disclosure

If you discover a security vulnerability, please report it responsibly:

1. **Do not** open a public GitHub issue for security-related concerns.
2. Open a [GitHub Security Advisory](https://github.com/mapleDevJS/netspeed-cli/security/advisories/new).
3. Include as much detail as possible:
   - Description of the vulnerability
   - Steps to reproduce
   - Potential impact
   - Suggested fix (if available)

Response time: Within 48 hours for initial acknowledgment.

## Security Audit Schedule

| Frequency | Activity |
|-----------|----------|
| Per-PR | `cargo clippy`, `cargo fmt --check`, `cargo deny check` |
| Per-merge | `cargo audit`, dependency review |
| Monthly | Full security review, dependency update check |
| Quarterly | Third-party security assessment |

## Appendix: Security-related Configuration

### TLS Version Configuration

```toml
# config.toml
tls_version = "1.3"  # Require TLS 1.3 (or use 1.2)
```

### Domain-restricted TLS

```bash
# Add speedtest.net/ookla.com domain restriction on top of normal TLS validation
netspeed-cli --restrict-tls-domains

# Use custom CA certificate
netspeed-cli --ca-cert /path/to/ca.pem
```

### Network Security

```bash
# Set HTTP timeout (affects TLS handshake timeout)
netspeed-cli --timeout 30

# Bind to specific source IP
netspeed-cli --source 192.168.1.100
```
