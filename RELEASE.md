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

- `CARGO_REGISTRY_TOKEN` repository secret with crates.io publish access.
- `RELEASE_TOKEN` repository secret with contents access to create release
  branches, tags, and GitHub Releases, plus pull request write access in
  `mapleDevJS/netspeed-cli`. Use a PAT or GitHub App token so
  tag pushes can trigger the publishing workflow. No protection bypass is needed.
- `HOMEBREW_TAP_TOKEN` repository secret with branch and PR access to
  `mapleDevJS/homebrew-tap`.
- `main` contains the changes intended for release.
- The requested version is greater than the latest `vX.Y.Z` tag and is not
  already published on crates.io.
- Release Actions require a `RELEASE_TOKEN`, `CARGO_REGISTRY_TOKEN`, and
  `HOMEBREW_TAP_TOKEN` with the permissions described above.

## Release Steps

### 1. Prepare `develop`

```bash
git checkout develop
git pull origin develop
just ci-local
```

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
tagging or publishing. Check out the version PR head and run `just ci-local`.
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
| `publish-crates-io` | Verifies and publishes the crate to crates.io |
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

## Release Readiness

The `Release Readiness` workflow runs the complete gate on manual dispatch.
There are no scheduled or PR-triggered repository workflows. Run `just ci-local`
before pushing and `just release-sync` to check published channel drift. Hosted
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
