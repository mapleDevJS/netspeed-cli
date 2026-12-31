# Release Process

Releases are built and published from the **`main`** branch. Development flows
from **`develop`** to `main` by pull request, then the manual GitHub Actions
release workflow prepares a version PR. After it merges, rerun the workflow
to tag the approved commit on `main`. Branch protection stays enabled.

## Workflow

```text
develop --(PR)--> main --(version PR + merge)--> main --(tag)--> publishing
```

## Prerequisites

- crates.io Trusted Publishing configured for the `netspeed-cli` crate and a
  `crates-io` GitHub environment (see [crates.io Trusted Publishing](#cratesio-trusted-publishing)).
  No long-lived crates.io token is used by the publish job.
- `RELEASE_TOKEN` repository secret with contents access to create release
  branches, tags, and GitHub Releases, plus pull request write access in
  `mapleDevJS/netspeed-cli`. Use a PAT or GitHub App token so
  tag pushes can trigger the publishing workflow. No protection bypass is needed.
- `HOMEBREW_TAP_TOKEN` repository secret with branch and PR access to
  `mapleDevJS/homebrew-tap`.
- `main` contains the changes intended for release.
- The requested version is greater than the latest `vX.Y.Z` tag and is not
  already published on crates.io.
- Release Actions require a `RELEASE_TOKEN` and `HOMEBREW_TAP_TOKEN` with the
  permissions described above, plus the Trusted Publishing setup.

## Release Steps

### 1. Prepare `develop`

```bash
git checkout develop
git pull origin develop
NETSPEED_BENCH_REF=main just ci-local
```

Every `just ci-local` run for a release sets `NETSPEED_BENCH_REF=main`; by default the benchmark
compares a branch only with the point where it left `develop` or `main`. Do not skip this run: before the release
PR merges, `main` is still the last release, so this is the run that catches small slowdowns that
added up across PRs. Keep local `main` current.

`just ci-local` checks only your own system. Before merging the release PR and the version PR, confirm
that the hosted `Tests` workflow passed on the PR head: it is the Ubuntu run.

Open and merge the release PR:

```bash
gh pr create --base main --head develop \
  --title "Release v<version>" \
  --body "Merge develop into main for v<version> release."
```

### 2. Start the Release Workflow

Run the canonical release workflow from `main`:

```bash
gh workflow run release.yml --ref main -f version=<version>
gh run list --workflow release.yml --limit 1
```

The legacy local command is intentionally non-mutating:

```bash
./scripts/release.sh <version>
```

It prints the `gh workflow run` command instead of editing files, committing,
tagging, or publishing.

### 3. Approve the Version PR, Then Tag

The first run opens `release/netspeed-cli-v<version>` against `main` with
Cargo versions, changelog, completions, and man page updates. It stops without
tagging or publishing.

Which platforms run when: a pull request runs `tests.yml` on Ubuntu (x86-64 and arm64); a push to
`develop` also runs the regular tests on Windows; macOS, the Windows release build and the full
platform matrix run only in `ci.yml`, started by hand as described here. Before preparing a release,
check that `Test (windows-latest)` passed on the `develop` commit being released.

Check out the version PR head and run
`NETSPEED_BENCH_REF=main just ci-local`.
Dispatch the platform matrix explicitly with
`gh workflow run ci.yml --ref release/netspeed-cli-v<version>` and verify the
successful run's head SHA matches the PR head before merging. The platform
matrix checks builds and automated tests. Record native VoiceOver and Windows
Terminal results separately using the [terminal acceptance checklist](docs/terminal-ui-native-acceptance.md).
Reruns preserve an existing preparation branch and reuse its open PR.

After the PR merges, dispatch `gh workflow run ci.yml --ref main` and wait for
the exact merged commit to pass. Tag preparation checks this result before
running its own release validation. Then run the release command again:

```bash
gh workflow run release.yml --ref main -f version=<version>
```

When `main` already has the requested package version, the workflow runs the
full release gates once, confirms the checked-out commit is the dispatch SHA
and that `main` did not advance, then creates an annotated tag linked to that
successful validation run. The tag push starts a separate publishing run; it
waits for that run to finish successfully and verifies the tag points to the
same commit before any build or publication job proceeds. A manually pushed
tag without matching validation evidence is rejected. If `main` advances,
rerun the command.

### 4. What the Tag Workflow Does

| Job | Responsibility |
|---|---|
| `release-context` | Validates the tag matches the package version and belongs to `main` |
| `validate-release` | Confirms the tag identity and successful release-validation run for the exact tag commit |
| `build-binaries` | Builds Linux, macOS, and Windows release binaries |
| `publish-github-release` | Creates the GitHub Release, checksums, SBOM, and uploads assets |
| `publish-crates-io` | Exchanges a GitHub OIDC token for a short-lived crates.io token and publishes the crate |
| `update-local-homebrew-formula` | Opens a PR against `main` for the in-repo formula |
| `homebrew-tap-pr` | Opens a PR in `mapleDevJS/homebrew-tap` with the updated formula |

### 5. Merge the Formula PRs

After the release workflow succeeds, review and merge both generated formula PRs
(the in-repo formula PR and the Homebrew tap PR).
This is the step that makes `brew upgrade netspeed-cli` pick up the new version.

### 6. Verify Channel Sync

```bash
scripts/check-release-sync.sh
```

Expected result: `Cargo.toml`, GitHub Releases, crates.io, the in-repo formula,
and the tap formula all report the same version.

## crates.io Trusted Publishing

`publish-crates-io` authenticates with
[crates.io Trusted Publishing](https://crates.io/docs/trusted-publishing) via
`rust-lang/crates-io-auth-action` (pinned to a full commit SHA). Only that job
has `id-token: write`; the exchanged token reaches only the
`cargo publish --locked` step. There is no static-token fallback.

### Maintainer setup (one-time, owner approval required)

Not done by the implementing PR. Complete before the next release:

1. On crates.io, open the `netspeed-cli` crate settings, Trusted Publishing,
   and add a GitHub configuration: owner `mapleDevJS`, repository
   `netspeed-cli`, workflow filename `release.yml`, environment `crates-io`.
2. In GitHub repository settings, create the `crates-io` environment. Its
   deployment branch/tag rules must allow the release tags (`v*`), not only
   `main`, because the job runs from the tag ref.
3. Keep the `CARGO_REGISTRY_TOKEN` secret and the old crates.io token until the
   first OIDC publication is verified. They are not a fallback in the job.

### After the first OIDC release

1. Confirm the `publish-crates-io` run exchanged credentials and the exact
   version exists on crates.io (`just release-sync`). Check the tap PR path
   separately. Log output must not contain token values.
2. With owner approval: delete the `CARGO_REGISTRY_TOKEN` secret, revoke the
   old crates.io token if no other authorized workflow uses it, and enable
   **Trusted Publishing Only** on the crate.

### Partial-release recovery

GitHub Release assets are published before the crate, and the tap PR waits on
crates.io and the Homebrew audit. If `publish-crates-io` fails:

1. Confirm whether the exact crate version is absent from crates.io. If it is
   present, do not republish.
2. Distinguish the cause. An exchange error (no matching Trusted Publisher,
   environment name mismatch, environment rules rejecting the tag) is a
   registry or environment fix. A workflow error is a YAML fix.
3. [Reruns reuse the original SHA and ref](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/re-run-workflows-and-jobs).
   Corrected YAML on `main` does not affect a rerun, and a retained secret does
   not repair an OIDC-only rerun. After a registry or environment fix, a rerun
   of the failed job is enough. A YAML fix needs a new patch release.
4. Any rerun or release needs maintainer approval. Never move an existing
   public tag.

## Release Readiness

The `Release Readiness` workflow runs the complete gate on manual dispatch.
No repository workflow is scheduled, and only `tests.yml` runs on PRs. Run
`NETSPEED_BENCH_REF=main just ci-local` before pushing and `just release-sync` to check published channel drift. Hosted
default CodeQL is configured separately. Manual readiness checks include:

- Rust formatting, clippy, unit/doc/socket tests, docs, package, and cargo-deny.
- Generated completions and man page are committed.
- `cargo publish --dry-run --locked` succeeds.
- The Homebrew formula renderer works with the latest released tag archive.
  Version PRs do not have a tag yet; the new archive is audited after publishing.
- Run `just release-sync` or dispatch `Release Readiness` to check for channel drift.

## Emergency Hotfix

```bash
git checkout main
git pull origin main
git checkout -b hotfix/critical-fix
# make the fix
git commit -m "fix: describe critical bug"
git push origin hotfix/critical-fix
gh pr create --base main --head hotfix/critical-fix
```

After the hotfix PR merges, run the release workflow with the next patch version.

## Version Numbering

This project follows Semantic Versioning:

- **Major**: breaking changes.
- **Minor**: backward-compatible features.
- **Patch**: backward-compatible fixes, docs/package/release corrections.

### Compatibility before 1.0

In the `0.x` series, patch releases do not intentionally break existing CLI or
automation contracts. A minor release may make an incompatible change only if
the release notes name the affected behavior and explain how to migrate.
Preserve old flags or output fields as deprecated aliases where practical.
Check flag names and defaults, exit codes, machine-readable JSON/JSONL/CSV output,
and the public Rust API when classifying the change. Consider the independent
[`methodology_version` policy](docs/METHODOLOGY.md#versioning-and-stability-commitment)
separately when measurement definitions change.

### Version provenance and methodology

- A development checkout keeps the last package version until release
  preparation. For bug reports and benchmarks, record `netspeed-cli --version`
  and `git rev-parse HEAD` (plus whether the checkout is dirty), not the package
  number alone.
- `netspeed-cli --methodology` points to the document at the corresponding
  release tag. For untagged development builds, read the document at the
  exact checkout. The normal release test suite checks that the printed URL
  matches the package version and that the methodology identifier in the document
  matches the identifier emitted by the CLI.
- Before tagging, review the methodology prose against the candidate code;
  automated checks cannot establish rule or formula equivalence. After
  publication, open the methodology URL from the released binary and verify
  the tag, then run `just release-sync` when the Homebrew formula PRs land.
