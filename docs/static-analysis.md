# Static Analysis Coverage

Status: **no workflow change proposed.** GitHub-managed CodeQL default setup already
covers pull requests and pushes. Adding a second CodeQL scanner would duplicate it.

## Inventory (verified 2026-12-17)

| Analysis | Where it runs | Trigger | Notes |
|---|---|---|---|
| CodeQL, **GitHub default setup** | GitHub-managed (`dynamic/github-code-scanning/codeql`) | PRs, pushes to `main` and `develop` | Enabled in repository settings, not in YAML. Runs have `event: dynamic`. |
| CodeQL, `.github/workflows/codeql.yml` ("Manual CodeQL") | Actions | `workflow_dispatch` only | Fallback. Cannot upload results while default setup is on (GitHub allows one setup at a time). |
| `cargo clippy -D warnings` | `tests.yml` quality job; `just lint`, `just qa`, `just ci-local` (and `ci.yml` on demand) | PRs, pushes to `main` and `develop`; local / pre-push hook | Linter. |
| `cargo audit`, `cargo deny` | `just qa`, `tests.yml` quality job (`cargo deny`); `security-audit.yml` | PRs, pushes to `main` and `develop`; local; manual | Dependency advisories, licenses, sources. |
| OpenSSF Scorecard | `security-scorecard.yml` | Manual; `publish_results: false` | JSON artifact and job summary with a `min_score` threshold; not uploaded to code scanning. |
| detect-secrets | `.pre-commit-config.yaml`, `.secrets.baseline` | Local pre-commit | Secret scanning, not SAST. |

Hosted CodeQL languages come from GitHub's own detection; the checked-in fallback lists
`actions, javascript-typescript, python, ruby, rust`. Only `rust` and `actions` have
source in this repository, so the others add run time and nothing else. Fix the list if the
fallback is ever promoted.

## Evidence: PR and exact `main` commit

GitHub's default setup analyzes the pull-request ref and then the commit that lands on
`main`. Because `main` takes squash merges, the PR head SHA differs from the `main` SHA, and
the pairing is by PR number.

| PR | PR run (head SHA) | `main` run (squash SHA) |
|---|---|---|
| [#155](https://github.com/mapleDevJS/netspeed-cli/pull/155) | [49940480437](https://github.com/mapleDevJS/netspeed-cli/actions/runs/49940480437) `e712657` success | [49944322911](https://github.com/mapleDevJS/netspeed-cli/actions/runs/49944322911) `796aaeb` success |
| [#159](https://github.com/mapleDevJS/netspeed-cli/pull/159) | [49966840940](https://github.com/mapleDevJS/netspeed-cli/actions/runs/49966840940) `b4db26f` success | [49967816502](https://github.com/mapleDevJS/netspeed-cli/actions/runs/49967816502) `eef3ded` success |
| [#150](https://github.com/mapleDevJS/netspeed-cli/pull/150) | [49937220236](https://github.com/mapleDevJS/netspeed-cli/actions/runs/49937220236) `864e088` success | [49939303944](https://github.com/mapleDevJS/netspeed-cli/actions/runs/49939303944) `baf6c18` success |

Source: `GET /repos/mapleDevJS/netspeed-cli/actions/runs` filtered to
`path = dynamic/github-code-scanning/codeql`. All 81 CodeQL runs in the 100 most recent
workflow runs (2026-12-15 to 2026-12-17) concluded `success`.

This is a point-in-time sample, not proof for every commit. Re-check with:

```bash
curl -s 'https://api.github.com/repos/mapleDevJS/netspeed-cli/actions/runs?per_page=100' \
  | jq -r '.workflow_runs[] | select(.path|test("codeql"))
           | [.id,.event,.head_branch,.head_sha[0:7],.conclusion] | @tsv'
```

## Skip paths to be aware of

- No skipped run was observed in the sample above. Before relying on a commit being
  analyzed, check for its run rather than assuming default setup covered it.
- PRs from forks do not get a write token, so results are not uploaded to the Security tab
  for them; the check still runs.
- `develop` → `main` release PRs re-analyze the same code. That is not a duplicate scanner.
- A run on a squash commit analyzes the merged tree, which is the tree that ships.

## Decision

Keep default setup as the single CodeQL source. Do not promote `codeql.yml` to PR/push
triggers: it would collide with default setup (the upload is rejected when both are
active) or force the owner to disable the managed setup. If the owner later prefers
checked-in advanced setup, the change is to disable default setup first and then
replace `workflow_dispatch` with:

```yaml
on:
  push:
    branches: [main, develop]
  pull_request:
    branches: [main, develop]
  workflow_dispatch:
permissions:
  contents: read
```

with the job keeping `security-events: write` and the `pull_request` (not
`pull_request_target`) trigger so untrusted PR code never runs with a privileged token.
That swap needs the owner's approval; this document does not change the setting and
the repository's workflow policy (see CONTRIBUTING.md) stays as it is.

## Scorecard SAST

First scored result, 2026-12-17, `main` at `bf8de23`, Scorecard v5.7.0
([run 49986224068](https://github.com/mapleDevJS/netspeed-cli/actions/runs/49986224068)): **aggregate 7.9, SAST 10/10** ("SAST tool is run on all
commits").

| Check | Score | Reason reported by Scorecard |
|---|---|---|
| SAST | 10 | SAST tool is run on all commits |
| CI-Tests | 9 | 27 of 30 merged PRs checked by a CI test |
| Code-Review | 0 | 0 of 27 approved changesets (see [review-policy.md](review-policy.md)) |
| CII-Best-Practices | 0 | No effort to earn an OpenSSF Best Practices badge detected (see [openssf-best-practices.md](openssf-best-practices.md)) |
| Contributors | 0 | 0 contributing companies or organizations |
| Signed-Releases | 0 | No signed releases or provenance |
| Branch-Protection | not scored (-1) | Internal error: the workflow's token cannot read classic branch protection. Not a finding about the repository; excluded from the aggregate |
| All other checks | 10 | Binary-Artifacts, Dangerous-Workflow, Dependency-Update-Tool, Fuzzing, License, Maintained, Packaging, Pinned-Dependencies, Security-Policy, Token-Permissions, Vulnerabilities |

**No before and after comparison is possible.** The earlier runs
([44556384053](https://github.com/mapleDevJS/netspeed-cli/actions/runs/44556384053),
2026-11-19, and [49980734976](https://github.com/mapleDevJS/netspeed-cli/actions/runs/49980734976),
2026-12-17 before the workflow change) used SARIF, which carries no scores, so the previous
SAST value is unknown. Do not read the 10 as an improvement.

The workflow now writes JSON, prints this table in the job summary, and fails when the
aggregate is below the `min_score` input (default 7). Its threshold step is real: the
old one read a score the SARIF never contained and could not fail. The 7.9 aggregate
passes it today even with Code-Review, CII-Best-Practices, Contributors and Signed-Releases
at 0. Those four are where the remaining points are. A drop in any of the 10s would be
what turns the run red.

### After the OpenSSF Passing badge

Second result, 2026-12-17, `main` at `6b7c99a` (the release merge of #201), Scorecard v5.7.0
([run 50098266142](https://github.com/mapleDevJS/netspeed-cli/actions/runs/50098266142)):
**aggregate 8.1** (was 7.9). The comparison is valid this time: both runs are JSON.

| Check | First result | Now | Reason now |
|---|---|---|---|
| CII-Best-Practices | 0 | **5** | Badge detected: Passing (project 18288) |
| CI-Tests | 9 | 9 | 27 of 30 merged PRs checked by a CI test; the hosted `tests.yml` (#190) covers later PRs |
| Code-Review | 0 | 0 | 0 of 27 approved changesets |
| Contributors | 0 | 0 | No contributing companies or organizations |
| Signed-Releases | 0 | 0 | Tracked in #174 |
| Branch-Protection | -1 | -1 | Token cannot read classic branch protection |
| Every other check | 10 | 10 | Including SAST, Pinned-Dependencies, Token-Permissions, Vulnerabilities |

`Fuzzing` scores 10 ("project is fuzzed") but should not be cited as evidence: Scorecard only
detects that a `fuzz/` setup exists. The harness does not compile and is not run anywhere (see
[security-audit.md](security-audit.md#fuzz-testing)). The 5 for `CII-Best-Practices` is the
Passing level; the Silver and Gold levels score higher if they are ever earned.

To refresh: dispatch `Security Scorecard` on `main` (the action refuses any other branch)
and read the job summary or the `security-scorecard-results` artifact.

Individual findings belong in the private security workflow, not in issues or this file.
