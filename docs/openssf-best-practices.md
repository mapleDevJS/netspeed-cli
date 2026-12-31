# OpenSSF Best Practices Badge (Passing): Eligibility Assessment

Status: **Passing badge awarded, 2026-12-17**, project
[18288](https://www.bestpractices.dev/en/projects/18288/passing) (100% at the Passing level).
The owner registered the project and gave the answers; the repository-side checks below were
verified the same day. Silver and Gold are not pursued. The assessment below is kept as the
evidence behind the answers.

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
| `test_most`, `test_continuous_integration` | Met (suggested) | Coverage gate of 83% lines in `scripts/ci-checks.sh`; `just ci-local`; since #173, `tests.yml` runs `cargo test` on Ubuntu for every push and pull request to `develop` and `main`, and since #186 the other Ubuntu checks too. Coverage and benchmarks stay local (`just ci-local`) and `ci.yml` stays manual |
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
| `no_leaked_credentials` | **Verify** | `detect-secrets` baseline exists (`.secrets.baseline`). `tests/fixtures/tls-key.pem.txt` is a test fixture key; confirm it protects nothing real |

### Analysis

| Criterion | Status | Evidence |
|---|---|---|
| `static_analysis` | Met | CodeQL default setup (all 81 recent runs passed) plus clippy; see [static-analysis.md](static-analysis.md) |
| `static_analysis_common_vulnerabilities`, `static_analysis_often` | Met (suggested) | CodeQL on every PR and push to `main`/`develop` |
| `static_analysis_fixed` | Met | 0 open CodeQL alerts on 2026-12-17; the two Scorecard score alerts (#96, #124) are dismissed as score findings, not code defects |
| `dynamic_analysis` | **Unmet** (suggested) | The `fuzz/` harness does not compile (it calls the private `parse_ip_from_xml`, has no `fuzz_targets/`, and is not run anywhere); the test suite is the only dynamic check. Repair tracked in #209 |
| `dynamic_analysis_unsafe` | N/A | Rust, memory-safe |
| `dynamic_analysis_enable_assertions` | N/A | No dynamic-analysis run to enable assertions in |
| `dynamic_analysis_fixed` | Likely N/A | No findings known |

## Short gap list

Results of the five verifications (2026-12-17):

1. Response rate: no human-filed issues exist (the 18 issues not opened by the owner were
   opened by `github-actions` and are closed), so the response criteria are N/A.
2. Private vulnerability reporting: it was off; the owner approved enabling it and it is on.
3. `cargo audit` and `cargo deny check advisories`: clean on 319 crates. No open CodeQL alerts.
4. `tests/fixtures/tls-key.pem.txt` is used only from `#[cfg(test)]` code and tests. The owner
   attested it is a throwaway test key.
5. Secure-design and common-error knowledge: attested by the owner on the form.

Known gap (answered honestly on the form): `dynamic_analysis` is Unmet because the fuzz harness
is not functional (#209). It is a SUGGESTED criterion, which may be Unmet with a justification.
`test_continuous_integration` was first answered Unmet because hosted CI was manual-only; since
#173 `tests.yml` runs the tests on every push and pull request, so it is Met (table above). If the
form still says Unmet, the owner updates that answer.

Already addressed in this change: `SECURITY.md` listed `0.10.x` as the supported version
while the current release is 0.15.0; the test-policy sentence was missing from
`CONTRIBUTING.md`.

## Scorecard

Baseline 2026-12-17 ([run 49986224068](https://github.com/mapleDevJS/netspeed-cli/actions/runs/49986224068)):
`CII-Best-Practices` was **0** ("no effort to earn an OpenSSF best practices badge detected").
After the award ([run 50098266142](https://github.com/mapleDevJS/netspeed-cli/actions/runs/50098266142),
`main` at `6b7c99a`) it is **5** ("badge detected: Passing") and the aggregate went from 7.9 to
8.1; the full table is in [static-analysis.md](static-analysis.md#after-the-openssf-passing-badge).
Scorecard's `Fuzzing` check scores 10 only because a `fuzz/` setup exists, which does not
contradict the Unmet `dynamic_analysis` answer above. The Scorecard SARIF upload was removed, so
code-scanning alert #96 (the old score) will not refresh; it stays dismissed.

## Keeping the badge

The badge is not permanent: the owner must re-answer the form if criteria change or a
criterion stops being true (for example, if hosted CI stays manual-only, keep that
justification current). Re-read <https://www.bestpractices.dev/en/criteria/0> before each
major release.
