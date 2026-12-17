# Static Analysis Coverage

Status: **no workflow change proposed.** GitHub-managed CodeQL default setup already
covers pull requests and pushes. Adding a second CodeQL scanner would duplicate it.

## Inventory (verified 2026-12-17)

| Analysis | Where it runs | Trigger | Notes |
|---|---|---|---|
| CodeQL, **GitHub default setup** | GitHub-managed (`dynamic/github-code-scanning/codeql`) | PRs, pushes to `main` and `develop` | Enabled in repository settings, not in YAML. Runs have `event: dynamic`. |
| CodeQL, `.github/workflows/codeql.yml` ("Manual CodeQL") | Actions | `workflow_dispatch` only | Fallback. Cannot upload results while default setup is on (GitHub allows one setup at a time). |
| `cargo clippy -D warnings` | `just lint`, `just qa`, `just ci-local` (and `ci.yml` on demand) | Local / pre-push hook | Linter, runs on the pushed candidate commit. |
| `cargo audit`, `cargo deny` | `just qa`; `security-audit.yml` | Local / manual | Dependency advisories, licenses, sources. |
| OpenSSF Scorecard | `security-scorecard.yml` | Manual; `publish_results: false` | Results go to code scanning when run manually. |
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
the repository's manual-only workflow policy (see CONTRIBUTING.md) stays as it is.

## Scorecard SAST

A SAST score is **not recorded**, because the `Security Scorecard` workflow cannot produce
one as written.

| Run | Date | Commit | Result |
|---|---|---|---|
| [44556384053](https://github.com/mapleDevJS/netspeed-cli/actions/runs/44556384053) | 2026-11-19 | `3ccf072` | Succeeded; no per-check scores in its SARIF |
| [49980734976](https://github.com/mapleDevJS/netspeed-cli/actions/runs/49980734976) | 2026-12-17 | `eef3ded` (`main`) | Succeeded; no per-check scores in its SARIF |

Both artifacts (`security-scorecard-results`) have the same shape: one rule
(`Branch-Protection`), zero results, and no aggregate or per-check score. SARIF output
lists findings, not scores, so SAST, Code-Review and the other checks do not appear in it. No
before and after comparison is possible from these runs.

Two consequences for the workflow:

- The `Fail if score is below threshold` step reads `.runs[0].properties.score`, which is
  absent from the SARIF, so it evaluates `null` and **never fails**. A green run does
  not mean the score is 7 or higher.
- Getting numbers needs JSON output. Either set `results_format: json` in
  `security-scorecard.yml` (and drop the SARIF upload and the `jq` steps that depend on
  it), or run the CLI locally with a GitHub token:
  `scorecard --repo=github.com/mapleDevJS/netspeed-cli --checks=SAST,Code-Review,CII-Best-Practices --format json`.
  Both are the owner's call. The first changes a workflow file, and the second uses the
  owner's token.

Scorecard's SAST check inspects recent merged PRs for a CodeQL run, so the score should
rise as the PRs listed above age into its window. Record the before and after numbers once
they exist, rather than assuming.

Individual findings belong in the private security workflow, not in issues or this file.
