# Contributing to netspeed-cli

Plans and non-goals are in [ROADMAP.md](ROADMAP.md).

Thank you for your interest in contributing to netspeed-cli! All contributions are welcome.

## Contributor License Agreement

Before a pull request can be merged, you must agree to the
[Contributor License Agreement](CLA.md). When you open your first pull request, the
CLA Assistant bot comments with instructions; sign once and the signature covers your
later contributions. Checking the box in the PR template is a reminder only, and the
bot is what gates the merge.

- **You keep your copyright.** The CLA is a license grant, not an assignment.
- **netspeed-cli stays MIT-licensed**, and every existing release stays MIT forever.
  The CLA lets the maintainer also offer the code under other terms in the future
  (for example a commercial or hosted tier).
- **It applies to contributors only.** You do not need to sign anything to use the CLI
  or to open an issue.

Maintainers: bot setup and the manual test-PR check are in
[docs/branch-protection-setup.md](docs/branch-protection-setup.md#cla-assistant-owner-only-setup).

## Getting Started

### Prerequisites

- Rust 1.86 or later
- `cargo` package manager
- Node.js (for commitlint, optional but recommended)

### Setup

```bash
git clone https://github.com/mapleDevJS/netspeed-cli.git
cd netspeed-cli
cargo build

# Install commitlint for commit message validation (optional but recommended)
npm install -D @commitlint/config-conventional

# Install pre-commit hooks
pip install pre-commit
pre-commit install
```

Note: the repo includes `.cargo/config.toml` to set `SDKROOT` on macOS. This avoids sandbox-related `xcrun` SDK cache warnings during local builds and CI.

### Running Tests

```bash
just qa
```

Socket-binding integration tests are run separately:

```bash
just test-socket
```

### Code Style

This project follows standard Rust formatting with clippy lints enabled:

```bash
cargo fmt          # Format code
cargo clippy       # Run linter
cargo clippy -- -D warnings  # Fail on any warning

# Generate changelog from conventional commits (requires git-cliff)
cargo install git-cliff
just changelog     # Updates CHANGELOG.md
```

Local checks and CI use `scripts/ci-checks.sh` to avoid command drift. Install
Python 3.11+, `just`, `actionlint`, `shellcheck`, and `cargo-deny`, plus Rust 1.86:

```bash
brew install python just actionlint shellcheck
cargo install cargo-deny cargo-llvm-cov --locked
rustup toolchain install 1.86 --profile minimal
rustup component add llvm-tools-preview --toolchain stable
# Install and start a Docker engine, plus act, for Ubuntu checks.
brew install act colima docker
colima start
just install-hooks
just ci-local
```

`just qa` runs workflow lint, formatting, clippy, documentation, package and
generated-doc verification, release-script tests, dependency/license checks,
regular and socket tests, a release build, and MSRV verification. It checks the
native host; it does not establish Windows or Linux compatibility on macOS.
Local packaging includes uncommitted changes for review; CI packaging requires a
clean checkout. Hooks are local and bypassable.

`just qa-full` adds a publication **dry run**, coverage with CI's 83% line
threshold, and a benchmark comparison against the local `main` commit. Install
`cargo-llvm-cov` and `llvm-tools-preview` first. `just bench-compare <ref>` measures
an immutable reference and the candidate serially on the same machine; no GitHub
API is needed. Keep local `main` current. Regressions fail the gate.

`just ci-local` runs `qa-full` followed by the Ubuntu test and quality jobs through
Docker. The installed pre-push hook runs this entire gate, requires a clean
candidate, rejects pushes of a different checked-out commit, and checks that the
candidate did not change during validation. This is the local replacement for
routine hosted CI. Install it in every clone with `just install-hooks`.

The hook picks the gate from what the push changed (`scripts/push-scope.sh`):

| Push | Gate |
|---|---|
| No tree change against the push base (for example a merge of `main` into `develop` that only adds a squash commit) | None: there is nothing new to validate |
| Only `docs/*.md`, `CONTRIBUTING.md`, `SECURITY.md` and `CHANGELOG.md` | `just docs-check` (script tests and a relative-link check) |
| Only the files above plus release and security tooling (`release*.yml`, `security-*.yml`, `codeql.yml`,
  `dependabot.yml`, issue and PR templates, release scripts, `check_doc_links.py`, `scripts/test_*.py`) | `just tooling-check` (docs check, actionlint and shellcheck) |
| Anything else, or anything the script cannot classify | `just ci-local` |

Files that define the gate itself (`ci.yml`, `ci-checks.sh`, `pre-push.sh`, `push-scope.sh`,
`act-local.sh`, the `Justfile`) always take the full gate.

`README.md` is not on the docs list because `scripts/check_readme.py` verifies it against
the built `--help`. The base is the remote tip of the branch, or the merge-base with
`origin/develop` for a new branch. Set `NETSPEED_FULL_GATE=1` to force `just ci-local`.

The benchmark comparison in the full gate (`scripts/bench-compare.sh`) runs only when
`src/`, `benches/`, `Cargo.toml`, `Cargo.lock`, `build.rs`, `.cargo/`,
or `rust-toolchain.toml` differ from the reference (`main`);
otherwise it would compare a tree against itself and can fail on noise. Set
`NETSPEED_FORCE_BENCH=1` to force it. Re-run `just install-hooks` to pick up changes to
the hook.

`just ci-local` and `scripts/ci-checks.sh` print a per-stage timing table at the end.
Measured on one idle machine with warm caches (2026-12-17, sum of stage times):

| Stage group | Seconds |
|---|---|
| Native checks (fmt, clippy, doc, package, tests, coverage, publish dry run, script tests) | 135 |
| Benchmark comparison (only when benchmark-relevant files differ) | 591 |
| Docker `act-test` | 136 |
| Docker `act-quality` | 112 |

A full gate with a benchmark is about 16 minutes; without one, about 6.5 minutes. The
benchmark run was measured against an out-of-date local `main`, so treat it as approximate.
Tests run natively, again under coverage and again in Docker, but a native suite costs about
20 seconds, so the repeats are not the main cost. The benchmark and Docker jobs are.

For workflow debugging with Docker running:

```bash
just workflow-lint
just act-test
just act-quality
```

The `act` commands select only Ubuntu jobs in `ci.yml`; they do not run publishing,
issue creation, or Codecov upload. Initial execution downloads runner images and
actions. The wrapper respects `DOCKER_HOST` or the selected Docker context.
Linked worktrees expose their shared Git metadata read-only inside the runner;
local runner jobs trust the copied checkout for Git's ownership checks.
The newer action cache handles pinned commits, and local quality
packaging includes uncommitted changes. The daemon socket inside the runner is `/var/run/docker.sock`, which
also works with Colima's VM socket layout. They use the container's native architecture; add
`--container-architecture linux/amd64` to the underlying `act` command when
checking x86 Linux on Apple Silicon. Containers approximate GitHub runners;
local success does not replace exact-commit GitHub release validation.

Pushes and PRs to `develop` and `main` trigger exactly one light hosted workflow,
`tests.yml` (`cargo test` on Ubuntu, no matrix), so every commit on a shared branch has an
automatic test run. Every other non-release workflow is manual-only; there are no Actions
schedules. The full gate stays local (`just ci-local`). Dependabot
updates still arrive, but automatic merge enablement is now manual so it cannot
assume hosted checks ran. Run `just release-sync` locally when checking released
channel drift; there is no background drift monitor.

Release publishing retains its manual preparation and tag-triggered publication,
including successful exact-commit validation. `ci.yml` is available for explicit
manual platform checks and `act`; it never runs automatically. The local gate
covers the native host plus Linux; Windows requires a Windows machine or an
explicit manual matrix run. Local success does not establish Windows acceptance.

Hooks remain bypassable and require the developer machine to be available.
Default-setup CodeQL is still enabled in GitHub settings and can trigger
automatic security runs separately. Disabling that security control requires
explicit owner authorization. The prepared `Manual CodeQL` workflow requires
default setup to be disabled first. Local clippy, workflow lint, and dependency
checks do not provide equivalent CodeQL analysis.
Repository rules are also separate. Remove required CI contexts from rules for branches
that now use local validation; do not leave merges waiting for manual checks.
Full local checks need network access for tools, dependencies, and advisories.

## Development Workflow

1. **Fork** the repository
2. **Create a branch** from `develop` (or `main` for hotfixes)
3. **Make your changes** with tests
4. **Run verification**: `just ci-local`
5. **Submit a PR** against `develop` (or `main` for hotfixes)

### Documentation in the same PR

Every user-visible change checks `README.md`, the `description` in `Cargo.toml`,
`--help` and related docs in the same PR, or says in the PR why no user-facing
update is needed. `python3 scripts/check_readme.py` (part of `just qa`) verifies what a
script can: flags, value lists and defaults against the built `--help`, relative links
and anchors, and the README and description inside the `.crate` Cargo builds. It
cannot judge explanatory prose such as how servers are selected, so review that by
hand and record it in the PR. Never edit `--help` to match the README; the code is the
source of truth.

### Review

The project has one maintainer, so independent human review is not available. Changes to
network/TLS code, dependencies, CI and release tooling, and security policy get an
automated review and the checks listed in [docs/review-policy.md](docs/review-policy.md),
which also covers the emergency exception and the repository ruleset to apply once a
second reviewer exists. Static-analysis coverage is described in
[docs/static-analysis.md](docs/static-analysis.md).

### Pull request verification record

Repository YAML workflows do not run automatically for pull requests. Before
requesting review, record the candidate commit SHA and the result of
`just ci-local` in the PR description. If the change needs platform-specific
evidence, record each platform as PASS, FAIL, or NOT RUN; macOS checks do not
establish Windows acceptance. For a release candidate, also dispatch `ci.yml`
against the candidate branch and link the successful run only after confirming
its head SHA matches the PR commit. A local hook or a self-reported pass is not
hosted enforcement, so reviewers should treat missing evidence as unverified.

### Branch Strategy

| Branch | Purpose |
|---|---|
| `main` | Stable releases only |
| `develop` | Integration branch for features and fixes |
| Feature branches | `feature/your-feature-name` (branch from `develop`) |
| Hotfix branches | `hotfix/issue-description` (branch from `main`) |

**PR rules:**
- Feature PRs → target `develop`
- Release PRs → `develop` → `main` (see [Release Process](#release-process))
- Hotfix PRs → target `main` directly

## Release Process

Releases are published from **`main`** via CI automation. See [RELEASE.md](RELEASE.md)
for the complete release workflow.

**Quick summary:**
1. Develop on `develop`
2. Open PR `develop` → `main`
3. Merge PR to `main`
4. Run `gh workflow run release.yml --ref main -f version=<version>`
5. Run `just ci-local`, then review and merge the version PR
6. Run the same workflow command again; it validates the exact `main` commit,
   tags it, and starts publication
7. Review and merge the generated formula PRs

`./scripts/release.sh <version>` is a non-mutating compatibility wrapper that
prints the canonical workflow command. Hosted validation and maintenance are
manual-only outside tag publication and the light `tests.yml` run. Dependency updates are managed by Dependabot.

## Source file headers

Every Rust file starts with the SPDX identifier and copyright notice (two `//` lines).
`python3 scripts/check_spdx_headers.py --fix` adds them to new files; the script tests fail
when a tracked `.rs` file lacks them.

## Issues

Titles use the commit style: `type(scope): imperative summary`, with type one of `feat`, `fix`,
`perf`, `refactor`, `docs`, `test`, `build`, `ci`, `chore`, or `tracking` for an umbrella issue.
Use the issue forms; the Task form is for planned work (Why, To do, Acceptance criteria).

| Kind | Where it lives |
|---|---|
| Type | One of `bug`, `enhancement`, `documentation`, `chore` |
| Area | `ci`, `security`, `release`, `testing`, `openssf` (and `openssf: silver` / `openssf: gold`) |
| Priority | `priority: high`, `priority: medium` or `priority: low` |
| When | Milestone: **Near-term** (next few weeks), **Next release**, **Backlog** (accepted, not scheduled) |

Every open issue has a type, a priority and a milestone. `Closes #N` in a commit only closes
the issue once it reaches the default branch, and feature work merges into `develop` first.
After a release reaches `main`, run
`python3 scripts/close_shipped_issues.py <previous-tag> --release <tag>` to see which issues
shipped, then add `--apply` to close them.

## What to Contribute

### Bug Fixes

If you find a bug, please:
1. Check existing issues to avoid duplicates
2. Open an issue if none exists
3. Submit a PR with a test that reproduces the bug and the fix

### New Features

For new features:
1. Open an issue first to discuss the approach
2. Wait for maintainer approval
3. Implement with tests and documentation
4. Submit a PR

### Documentation

Documentation improvements are always welcome:
- README clarifications
- Code comments
- Module-level doc comments (use `///` and `//!`)
- Examples and usage guides

#### Version Badges

The README includes live version badges that auto-update on every release:

| Badge | Source | Updates when |
|---|---|---|
| Crates.io | crates.io index | `cargo publish` completes |
| GitHub Release | GitHub releases API | tag is created |
| Homebrew | Homebrew formula repo | formula is updated |

**Do not hardcode version numbers in the README.** The badges pull the current version dynamically. If you see a hardcoded version, it should be replaced with a badge or removed.

## Testing Guidelines

- New functionality and bug fixes come with tests in the same PR. A PR that adds behavior
  without a test must say why in its description.
- Write unit tests for pure functions
- Write integration tests for CLI behavior
- Use `wiremock` for HTTP mocking in network tests
- Tests should be fast and deterministic
- Avoid tests that require real network access
- Mark socket-binding tests as ignored unless they are meant for the dedicated socket lane

### Test Locations

- `src/*/mod.rs` — inline unit tests in `#[cfg(test)]` modules
- `tests/integration_test.rs` — CLI integration tests
- `tests/mock_network_test.rs` — socket-binding HTTP mocking tests
- `tests/integration_upload_fetch_test.rs` — socket-binding upload/protocol tests
- `tests/e2e_test.rs` — socket-binding mocked end-to-end tests

## Code Conventions

- Follow [SOLID](https://en.wikipedia.org/wiki/SOLID) principles
- Use `#[must_use]` on pure functions
- Add `# Errors` section to `///` docs for `Result`-returning functions
- Keep modules focused on a single concern
- No dead code — remove unused functions and dependencies
- Error types go in `error.rs`, data types in `types.rs`

## Commit Messages

Follow [Conventional Commits](https://www.conventionalcommits.org/) format:

```
feat: add peak speed detection
fix: resolve XML parsing error on some servers
docs: update README installation instructions
test: add config file loading tests
ci: add cargo-audit job
```

**Commit types:** `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `revert`

A pre-commit hook validates commit messages. Use `npm install -D @commitlint/config-conventional` to enable local validation.

Changelog PR generation is available on demand from `develop`:

```bash
gh workflow run changelog.yml --ref develop
```

Dependency update PRs are managed by Dependabot. Run the Lock File Check
workflow manually when you need an additional dependency freshness report.

## Questions?

If you have questions, feel free to:
- Open a [Discussion](https://github.com/mapleDevJS/netspeed-cli/discussions)
- Ask in an existing issue

## License

netspeed-cli is distributed under the [MIT License](LICENSE). By contributing, you agree to
the [Contributor License Agreement](CLA.md), which licenses your contribution to the
maintainer (including the right to sublicense and relicense it) while you keep your
copyright.

### Benchmark regression checks

Use `just bench-baseline` to save a local Criterion baseline, then `just bench-regression` after making changes. The comparison fails when the current mean's lower confidence bound exceeds the baseline's upper bound by more than 10%; missing benchmarks also fail.

CI selects the latest successful manual CI run on `main` and measures that commit on the current runner. If no reference exists, CI reports a bootstrap run. Benchmark comparisons use the same script locally and in CI.

The release workflow renders the formula for the released tag and runs Homebrew installation and audit after the GitHub release exists. The tap PR depends on that audit passing.

CI coverage includes the default suite and the local socket suites, including production orchestration, before enforcing the 83% line threshold. Coverage collection uses `--no-report` for each suite and a single `cargo llvm-cov report` to merge the results.

Release tags must match the package version (`vX.Y.Z`) and point to a commit on `main`. `scripts/validate-release.py` checks identity before release QA; binary builds and publishing depend on that gate. Test release validation locally with `python3 -m unittest discover -s scripts -p 'test_*.py'`. CLI integration tests execute Cargo’s built binary and use dry-run for configuration checks, without contacting public speedtest services.
