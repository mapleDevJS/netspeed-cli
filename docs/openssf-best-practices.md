# OpenSSF Best Practices Badge (Passing): Eligibility Assessment

Status: **assessment only.** Nothing has been registered, submitted, attested or displayed.
The badge is awarded only after the owner answers the questionnaire at
[bestpractices.dev](https://www.bestpractices.dev/) and the answers pass. Self-attested
items below marked *owner* cannot be answered from the repository.

Criteria source: <https://www.bestpractices.dev/en/criteria/0> (read 2026-12-17). Re-read it
before applying; the criteria change over time.

## Recommendation

**Go, as a low-effort task.** On this evidence the project meets or is likely to meet
nearly every MUST. The remaining work is a handful of owner attestations and four
verifications; there is no policy change needed. Effort: about one hour once the owner
has an account on bestpractices.dev.

The badge is optional. It moves the Scorecard `CII-Best-Practices` check, which is separate
from the Code-Review check in [review-policy.md](review-policy.md), and it does not change
the lack of independent review. Do not describe it as fixing that.

Decision needed from the owner: **go / no-go.** If deferred, record the reason in the issue.

## Evidence checklist

Legend: **Met** = evidence in the repo or public GitHub data; **Verify** = likely met but
needs a check I could not make; **Owner** = attestation only the maintainer can give.

### Basics

| Criterion | Status | Evidence |
|---|---|---|
| `description_good` | Met | README opens with what the tool does |
| `interact`, `contribution`, `contribution_requirements` | Met | README install/usage; `CONTRIBUTING.md` covers PR flow, `just ci-local`, `cargo fmt`/`clippy`, commit style |
| `floss_license`, `license_location` | Met | MIT, `LICENSE` at repo root (GitHub reports `MIT`) |
| `documentation_basics`, `documentation_interface` | Met | README, `--help`, man page `netspeed-cli.1`, `docs/` |
| `sites_https` | Met | GitHub, crates.io and Homebrew taps are served over HTTPS |
| `discussion` | Met | GitHub Issues, PRs and Discussions (`has_discussions: true`) |
| `english` | Met | All docs and issues in English |
| `maintained` | Met | Releases through v0.15.0 (2026-12-17); active commits |

### Change control

| Criterion | Status | Evidence |
|---|---|---|
| `repo_public`, `repo_track`, `repo_interim`, `repo_distributed` | Met | Public git repo with `develop` integration branch |
| `version_unique`, `version_semver`, `version_tags` | Met | `vX.Y.Z` tags, SemVer stated in `CHANGELOG.md` and `RELEASE.md` |
| `release_notes` | Met | `CHANGELOG.md` and GitHub Releases are written summaries, not `git log` |
| `release_notes_vulns` | Likely N/A | No CVE-assigned vulnerability in this project is known; confirm (*Owner*) |

### Reporting

| Criterion | Status | Evidence |
|---|---|---|
| `report_process`, `report_tracker`, `report_archive` | Met | GitHub Issues |
| `report_responses`, `enhancement_responses` | **Verify** | Need a count: share of bug reports and enhancement requests from the last 2-12 months that got a maintainer response. Not measured here |
| `vulnerability_report_process` | Met | `SECURITY.md` |
| `vulnerability_report_private` | **Verify** | `SECURITY.md` points to a GitHub Security Advisory. Confirm *Settings → Code security → Private vulnerability reporting* is on, or the link 404s for reporters |
| `vulnerability_report_response` | Likely N/A | `SECURITY.md` promises 48 hours; no reports known in the last 6 months (*Owner*) |

### Quality

| Criterion | Status | Evidence |
|---|---|---|
| `build`, `build_common_tools`, `build_floss_tools` | Met | `cargo build`, `Justfile`; Cargo is FLOSS |
| `test`, `test_invocation` | Met | `cargo test`, `just qa`; about 1,200 `#[test]` attributes in `src/` and `tests/` (counted with `rg`) |
| `test_most`, `test_continuous_integration` | Met (suggested) | Coverage gate of 83% lines in `scripts/ci-checks.sh`; `just ci-local` and manual `ci.yml`. CI is local/manual by design, which satisfies this as a suggestion, not as always-on automation |
| `test_policy`, `tests_documented_added` | Met after this change | `CONTRIBUTING.md` now states tests are required with new functionality; the PR template already has the checkbox |
| `tests_are_added` | **Verify** | Spot-check recent feature PRs (v0.15.0 dashboard change) for tests |
| `warnings`, `warnings_fixed`, `warnings_strict` | Met | `cargo clippy --all-targets --all-features -- -D warnings`, `clippy.toml` |

### Security

| Criterion | Status | Evidence |
|---|---|---|
| `know_secure_design`, `know_common_errors` | **Owner** | Attestation only. `docs/security-audit.md` (threat model) is supporting evidence |
| `crypto_*` | Met / N/A | TLS through `rustls`; the project implements no cryptography of its own. `crypto_published`, `crypto_call`, `crypto_floss` Met; password and key-generation items N/A |
| `delivery_mitm`, `delivery_unsigned` | Met | Releases on HTTPS (GitHub, crates.io). `SHA256SUMS.txt` is fetched over HTTPS and not used over http |
| `vulnerabilities_fixed_60_days`, `vulnerabilities_critical_fixed` | **Verify** | Run `cargo audit` and `cargo deny check` on the release commit and confirm no medium+ advisory older than 60 days is unpatched |
| `no_leaked_credentials` | **Verify** | `detect-secrets` baseline exists (`.secrets.baseline`). `tests/fixtures/tls-key.pem` is a test fixture key; confirm it protects nothing real |

### Analysis

| Criterion | Status | Evidence |
|---|---|---|
| `static_analysis` | Met | CodeQL default setup (all 81 recent runs passed) plus clippy; see [static-analysis.md](static-analysis.md) |
| `static_analysis_common_vulnerabilities`, `static_analysis_often` | Met (suggested) | CodeQL on every PR and push to `main`/`develop` |
| `static_analysis_fixed` | Likely N/A | Confirm there are no open medium+ CodeQL alerts in the Security tab (*Owner*) |
| `dynamic_analysis` | Met (suggested) | Test suite and `fuzz/` directory; confirm the fuzz targets are run before major releases |
| `dynamic_analysis_unsafe` | N/A | Rust, memory-safe |
| `dynamic_analysis_enable_assertions` | Met (suggested) | Tests run with debug assertions in `cargo test` |
| `dynamic_analysis_fixed` | Likely N/A | No findings known |

## Short gap list

1. **Verify**: the bug and enhancement response rate for the last 2-12 months.
2. **Verify**: private vulnerability reporting is enabled in repository settings.
3. **Verify**: `cargo audit` / `cargo deny check` on the release commit; no open medium+ CodeQL alerts.
4. **Verify**: fixture key in `tests/fixtures/` is test-only.
5. **Owner**: attest to secure-design knowledge and common vulnerability classes.

Already addressed in this change: `SECURITY.md` listed `0.10.x` as the supported version
while the current release is 0.15.0; the test-policy sentence was missing from
`CONTRIBUTING.md`.

## Not done, on purpose

- No account created, no project registered, no questionnaire answers submitted.
- No badge or badge URL added to the README.
- Scorecard baseline, 2026-12-17 ([run 49986224068](https://github.com/mapleDevJS/netspeed-cli/actions/runs/49986224068)): `CII-Best-Practices` is **0**
  ("no effort to earn an OpenSSF best practices badge detected"). The project is still not
  on the public Scorecard API. After an award, dispatch `Security Scorecard` on `main` and
  confirm `CII-Best-Practices` recognizes it before saying the check is fixed.

## If approved

1. Owner signs in with GitHub at bestpractices.dev and adds `mapleDevJS/netspeed-cli`.
2. Answer each criterion from the table above, with a URL for every Met item.
3. When awarded, add the badge link from the official project page to the README and
   record the project ID here.
4. Re-run Scorecard and record the before and after `CII-Best-Practices` result.
