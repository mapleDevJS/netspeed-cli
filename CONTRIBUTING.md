# Contributing to netspeed-cli

Plans and non-goals are in [ROADMAP.md](ROADMAP.md).

## Start here

| What you want to do | Where to go |
|---|---|
| Report an ordinary bug | Search [Issues](https://github.com/mapleDevJS/netspeed-cli/issues); include your CLI version, OS, and a minimal, redacted example. |
| Ask a usage question or float an idea | Use [Discussions](https://github.com/mapleDevJS/netspeed-cli/discussions). For a substantial change, agree on the scope before implementation. |
| Report a security vulnerability | Follow the [Security Policy](SECURITY.md#reporting-a-vulnerability) and report privately. |
| Report harassment or another conduct concern | Follow the [Code of Conduct](CODE_OF_CONDUCT.md#report-a-concern-privately) and report privately. |
| Submit a fix | Fork and branch from `develop`; open a focused PR back to `develop` and list what you verified. |

## AI-assisted contributions

Netspeed CLI is maintained by [mapleDevJS](https://github.com/mapleDevJS) and
developed with AI assistance. The person submitting a change reviews it,
verifies it, and is responsible for it. Disclose substantial AI assistance in
the PR description: name the tool and briefly say what it helped produce.
For example: “AI assistance: Claude Code helped draft the tests; I reviewed
the diff and ran the checks below.” Routine completion, formatting, or typo
corrections do not require a note.

Use the commit's real author identity. Reserve `Co-authored-by:` for actual
human co-authors, not tool suggestions, generated text, or bot review comments.
An optional `Assisted-by:` trailer can record tool use without assigning human
co-authorship. The `commit-msg` hook from `just install-hooks` rejects known AI
co-author trailers. Preserve existing credits, required attribution, and the bot
identity on genuine automated commits from Dependabot or GitHub Actions.
AI output or automated review is not independent approval.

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

For everyday development, use the Rust toolchain selected by
[`rust-toolchain.toml`](rust-toolchain.toml). Rust 1.86 is the minimum supported
version checked separately. Fork the repository first, then clone your fork:

```bash
git clone --branch develop https://github.com/YOUR_GITHUB_USERNAME/netspeed-cli.git
cd netspeed-cli
cargo build --locked
cargo test --locked
```

Run `cargo fmt --check` before opening a Rust PR. For socket integration tests,
use `just test-socket`. A smoke test on your machine is useful, but does not
replace the verification below. No gate needs Docker or `act`; they are only for
[debugging workflows](#running-the-ubuntu-jobs-locally).

### Full local verification

Local checks and CI use `scripts/ci-checks.sh` to avoid command drift. Install
Python 3.11+, `just`, `actionlint`, `shellcheck`, and `cargo-deny`, plus Rust 1.86:

```bash
brew install python just actionlint shellcheck
cargo install cargo-deny cargo-llvm-cov --locked
rustup toolchain install 1.86 --profile minimal
rustup component add llvm-tools-preview --toolchain stable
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
threshold, and a benchmark comparison against the commit your branch started from
(see [the benchmark comparison](#the-benchmark-comparison)). Install
`cargo-llvm-cov` and `llvm-tools-preview` first. `just bench-compare <ref>` measures
an immutable reference and the candidate serially on the same machine; no GitHub
API is needed. Regressions fail the gate.

`just ci-local` checks that the needed tools are installed, then runs `qa-full`. It covers your own
system only; [hosted checks cover Ubuntu](#which-checks-cover-what). The installed pre-push hook selects a gate by change scope, requires a clean
candidate, rejects pushes of a different checked-out commit, and checks that the
candidate did not change during validation. Set it up from a trusted checkout
with `just install-hooks`.

The hook picks the gate from what the push changed (`scripts/push-scope.sh`):

| Push | Gate |
|---|---|
| No tree change against the push base (for example a merge of `main` into `develop` that only adds a squash commit) | None: there is nothing new to validate |
| Only `docs/*.md`, `CONTRIBUTING.md`, `GLOSSARY.md`, `SECURITY.md` and `CHANGELOG.md` | `just docs-check` (script tests and a relative-link check) |
| Only the files above plus release and security tooling (`release*.yml`, `security-*.yml`, `codeql.yml`,
  `dependabot.yml`, issue and PR templates, release scripts, `act-local.sh`, `install-actionlint.sh`, `check_doc_links.py`, `scripts/test_*.py`) | `just tooling-check` (docs check, actionlint and shellcheck) |
| Any other change (source, tests, `Cargo.*`, `README.md`, other config) | `just qa`, the native fast gate |
| Files that define the gate itself (see below), or anything the script cannot classify | `just ci-local` |

The fast gate is what must hold for every push to `develop`: formatting, clippy, docs, package and
generated-doc checks, README check, script tests, `cargo deny`, regular and socket tests, a release
build and the MSRV check. Hosted `tests.yml` repeats them on Ubuntu, with the publication dry run, for
pull requests and for pushes to `develop` and `main`. A push to `develop` also runs the regular tests
on Windows, described [below](#which-checks-cover-what).
Coverage (83% lines), the local publication dry run and the benchmark comparison are not run on push; run `just ci-local` on the candidate commit before opening or merging
a PR (the verification record in [review-policy](docs/review-policy.md)) and before a release.
Settle open review questions first: any new commit needs a new run.

#### A push after `just ci-local`

When `just ci-local` passes, it records the commit it checked in the Git directory of that worktree
(`scripts/gate-record.sh`). Pushing that commit from the same worktree then skips the gate and names
the recorded run. A docs-only or tooling-only push still runs `just doc-links`, because
`just ci-local` does not check relative documentation links.

A run records nothing unless the working tree was clean and `HEAD`, the tool versions, the compiler
variables and the benchmark reference were the same at its start and its end. `just ci-local` first
removes the earlier record, so a failed or interrupted run leaves none. The push runs its normal gate when:

- the commit is new or amended;
- the version of `rustc` (stable or 1.86), Cargo, `cargo-llvm-cov`, `cargo-deny`, `actionlint`,
  ShellCheck, `just` or Python changed;
- a variable that changes how Cargo compiles changed: any whose name starts with `RUSTC`, `RUSTDOC`,
  `RUSTFLAGS`, `RUSTDOCFLAGS`, `CARGO_ENCODED_`, `CARGO_BUILD_`, `CARGO_PROFILE_` or `CARGO_TARGET_`;
- [the benchmark reference](#the-benchmark-comparison) is a different commit. If you set
  `NETSPEED_BENCH_REF` for `just ci-local`, set it for the push too;
- the record is missing or cannot be read.

The record does not cover what changes outside these, for example a new advisory in the database that
`cargo deny` reads, or your own Cargo configuration outside the repository.
`NETSPEED_FULL_GATE=1` ignores the record and runs the full gate. `NETSPEED_FORCE_BENCH=1` also
ignores it, and the push takes its usual gate.

The test and socket stages run through `scripts/with-test-home.sh`, which gives them an empty home
folder and fails if a test saves history there. A plain `cargo test` has no such protection, so give
a test its own folder whenever it saves results.

Files that define the gate itself (`ci.yml`, `tests.yml`, `ci-checks.sh`, `pre-push.sh`,
`push-scope.sh`, `gate-record.sh`, `stage-timer.sh`, `with-test-home.sh`, `check-local-ci-tools.sh`, `bench-compare.sh`,
`bench-relevant.sh`, `install-hooks.sh`, `deny.toml`, `rust-toolchain.toml`, the `Justfile`) always take the full gate
(or [a recorded pass of it](#a-push-after-just-ci-local)).
A script test fails when the gate runs a shell script that is neither in `gate_re` in `push-scope.sh`
nor a named exception in `scripts/test_gate_scope.py`.

`README.md` is not on the docs list because `scripts/check_readme.py` verifies it against
the built `--help`; the fast gate runs that check. The base is the remote tip of the branch. For a new
branch it is the merge-base with `origin/develop`, or with `origin/main` if the branch was cut from
`main` (that merge-base is then a descendant of the one with `origin/develop`), so a hotfix is
classified by its own changes. Set `NETSPEED_FULL_GATE=1` to force `just ci-local`.

Before any check runs, the hook prints its route and why, for example
`pre-push: scope=fast (changed files outside the docs and tooling allowlists: src/lib.rs)`.
The reason distinguishes a forced full gate (`NETSPEED_FULL_GATE=1`), a missing or failing classifier,
gate-defining files (named), and the `empty`, `docs`, `tooling` and `fast` routes. A full route is
never downgraded to a lighter gate: anything the hook cannot classify runs `just ci-local`, unless
[a recorded pass of that same gate](#a-push-after-just-ci-local) already covers the commit.

### Which checks cover what

| Suite | Native, `just ci-local` | Ubuntu, `tests.yml` on every PR | Manual `ci.yml` |
|---|---|---|---|
| Regular tests, both crates | Yes, and `netspeed-cli` again under coverage | Yes, x86-64 and arm64 | Ubuntu, macOS, Windows |
| Socket tests, both crates | Yes, and most of `netspeed-cli` again under coverage | Yes, x86-64 and arm64 | Ubuntu |
| Release build | Yes | Yes, x86-64 and arm64 | Ubuntu, macOS, Windows |
| Formatting, clippy, docs with warnings as errors, packaging, generated docs, README check, script tests, `cargo deny` | Yes | Yes | Ubuntu |
| Workflow lint, publication dry run, minimum Rust version (1.86) | Yes | Yes | Ubuntu |
| Relative documentation links | Only `just doc-links`, part of `just docs-check` and `just tooling-check` | Yes | No |
| Coverage threshold (83% lines) | Yes | No | Ubuntu |
| Benchmark comparison | Yes, when relevant files differ | No | Ubuntu |
| Probe loopback rehearsal | No | No | Ubuntu |

On macOS or Windows, `tests.yml` is therefore the only Ubuntu run before a merge, and a failure that
happens only on Linux appears after the push instead of before it. `tests.yml` also runs the regular
tests, socket tests and release build natively on Linux arm64 (`ubuntu-24.04-arm`); its other checks
run on x86-64 only.

Which platforms run when:

| When | Hosted runs |
|---|---|
| Pull request into `develop` or `main` | `tests.yml` on Ubuntu x86-64 and arm64 |
| Push to `develop` | The same, plus the regular tests on Windows (`Test (windows-latest)`) |
| Push to `main` | `tests.yml` on Ubuntu x86-64 and arm64 |
| Before a release | `ci.yml`, started by hand: Ubuntu, macOS and Windows |
| Release tag | `release.yml` builds the released binaries, including macOS and Windows |

The Windows job runs after the merge, so no pull request waits for it, and a failure shows on the
`develop` commit. A newer push does not cancel the run of an older `develop` commit. It sets
`NETSPEED_NO_FAIL_FAST=1`, so a failing test does not stop `scripts/ci-checks.sh test` from running
the other test binaries and the second crate. A compile error still stops all tests of its crate. It runs no socket tests and no release build. To run it on a branch before merging, use
`gh workflow run tests.yml --ref <branch>`. In `ci.yml`, a failure on one platform no longer cancels
the others.

No automatic check tests the musl builds or the released binaries, which
`release.yml` builds separately.

### The disk space check

Before their first stage, `just qa`, `just qa-full` and `just ci-local` check the free space on the
volume that holds the Cargo target directory, including a custom one. With too little, they stop and
print the space available, the space needed and how to free some. The check never deletes anything,
and single-stage commands such as `just lint` skip it. If the free space cannot be read, the gate
prints a warning and continues.

| Gate | Added by a cold run | Free space needed |
|---|---|---|
| `just qa` | 3.8 GiB | 6 GiB |
| `just qa-full`, `just ci-local` | 6.3 GiB, including the benchmark | 10 GiB |

Both gates were measured on macOS arm64 with Rust 1.101 (2026-12-29), each starting without any build
output. The full gate was measured by running `just qa-full` with the benchmark forced. The space
needed is about 1.6 times the measured value.

The check reads only the volume of the target directory that Cargo reports. Two stages can build
elsewhere. The benchmark always uses the checkout's own `target/`. Packaging follows only
`CARGO_TARGET_DIR`, so it also uses the checkout's `target/` when the target directory is set by
`CARGO_BUILD_TARGET_DIR` or a Cargo configuration file.

A warm target directory needs less, so set `NETSPEED_MIN_FREE_GIB=<whole number>` to use another
threshold for either gate, for example `NETSPEED_MIN_FREE_GIB=2 just qa`. `0` never stops the gate.

### The benchmark comparison

Run nothing else on the machine during a comparison: no builds, tests or other heavy programs. The
reference and the candidate are measured one after the other, so load during only one of them can look
like a regression or hide a real one.

The full gate measures the candidate against one reference commit (`scripts/bench-compare.sh`) and
prints which commit it chose and why. The first rule that applies wins:

1. An explicit reference: `just bench-compare <ref>`, or `NETSPEED_BENCH_REF=<ref>`, which also works
   for a full `just ci-local`.
2. The merge-base of the candidate and `origin/develop`, so a PR is measured only on what it changes.
   A branch cut from `main` uses its merge-base with `origin/main`, as for the push base above. A
   candidate already in `origin/main` does not: it would be compared with itself.
3. Local `main`, when the candidate commit is already in `origin/develop`, or when `origin/develop`
   is missing or shares no history with the candidate. Keep local `main` current.

Several small slowdowns can each pass against their own merge-base, so release runs set
`NETSPEED_BENCH_REF=main` (see [RELEASE.md](RELEASE.md)).

The comparison runs only when `src/`, `benches/`, `Cargo.toml`, `Cargo.lock`, `build.rs`, `.cargo/`
or `rust-toolchain.toml` differ from the reference; otherwise it would compare a tree against itself
and can fail on noise. `Cargo.toml` is compared by parsed content, ignoring only `package.include` and
`package.exclude`, so a packaging-only edit skips the benchmark. A manifest that is missing or cannot
be parsed on either side runs it. Set `NETSPEED_FORCE_BENCH=1` to force it.

### Keeping the installed hook current

`.githooks/` holds copies, so a checkout can contain a newer `scripts/pre-push.sh` while Git still
runs an older installed one that cannot warn about itself. Check without changing anything:

```bash
just hooks-status     # exit 1 unless every hook is up to date and runs in every worktree
just install-hooks    # install missing hooks, upgrade known older copies, change nothing else
```

`hooks-status` reports each hook as current, missing, stale (an earlier committed version of the
tracked script, or one that only another branch has), newer (`develop` or `main` has a later version
than this checkout) or custom.

The hooks live in the main checkout's `.githooks`, and `core.hooksPath` holds its full path, so they
also run in linked worktrees. `hooks-status` flags any other value. If it reports a relative path from
an older install, or you moved the checkout, run `just install-hooks` again.

`just install-hooks` is idempotent. It refuses to overwrite a custom hook or a different
`core.hooksPath`, and changes nothing in that case. After reviewing the custom hook,
`NETSPEED_HOOKS_FORCE=1 just install-hooks` moves it to `<hook>.custom-<timestamp>` and installs the
tracked one. Run it only from a trusted checkout: it installs that checkout's scripts. A current
hook also prints a warning when it differs from the checkout's `scripts/pre-push.sh`; it never runs
or replaces another copy itself.

`just ci-local` and `scripts/ci-checks.sh` print a per-stage timing table at the end.
Measured on one idle machine with warm caches (2026-12-17, sum of stage times):

| Stage group | Seconds |
|---|---|
| Native checks (fmt, clippy, doc, package, tests, coverage, publish dry run, script tests) | 135 |
| Benchmark comparison (only when benchmark-relevant files differ) | 591 |

The fast gate (`just qa`) is the native checks without coverage or the publish dry run, so it
costs well under the full gate's time; run `just qa` and read its timing table for your machine.
Without a benchmark, the full gate took 179 seconds on 2026-12-30, down from 503 with the Docker jobs
that it included until #186. A benchmark adds about 10 minutes, but that run was measured against an out-of-date local `main`, so treat it as approximate.
Tests run natively and again under coverage, but a native suite costs about 20 seconds, so the
repeat is not the main cost. The benchmark is.

### Running the Ubuntu jobs locally

No gate runs these. To debug a workflow, or to test on Linux arm64 from Apple Silicon, start Docker first:

```bash
brew install act colima docker
colima start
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

The checked-in `tests.yml` workflow targets pushes and PRs for `develop` and
`main` and runs the Ubuntu checks [listed above](#which-checks-cover-what), plus the Windows tests on
pushes to `develop`. Confirm that a check actually ran
on the PR before recording it as passed. It does not replace the full local
gate, managed CodeQL, or the manually dispatched release matrix. Dependency
updates are managed by Dependabot. Use `just release-sync` to check release
channel drift.

Release publishing retains its manual preparation and tag-triggered publication,
including successful exact-commit validation. `ci.yml` is available for explicit
manual platform checks and `act`; it never runs automatically. The local gate
covers the native host only; Windows is tested automatically only after a push to `develop`, and before
that needs a Windows machine or an explicit manual run. Local success does not establish Windows
acceptance.

Hooks remain bypassable and require the developer machine to be available.
Default-setup CodeQL is still enabled in GitHub settings and can trigger
automatic security runs separately. Disabling that security control requires
explicit owner authorization. The prepared `Manual CodeQL` workflow requires
default setup to be disabled first. Local clippy, workflow lint, and dependency
checks do not provide equivalent CodeQL analysis.
Branch-protection settings are separate from these contributor instructions.
Full local checks need network access for tools, dependencies, and advisories.

## Development Workflow

1. **Fork** the repository
2. **Create a branch** from `develop` (or `main` for hotfixes)
3. **Make your changes** with tests
4. **Run verification**: `just ci-local`
5. **Submit a PR** against `develop` (or `main` for hotfixes) and check that its hosted Ubuntu checks pass

### Documentation in the same PR

Every user-visible change checks `README.md`, the `description` in `Cargo.toml`,
`--help` and related docs in the same PR, or says in the PR why no user-facing
update is needed. `python3 scripts/check_readme.py` (part of `just qa`) verifies what a
script can: flags, value lists and defaults against the built `--help`, relative links
and anchors, and the README and description inside the `.crate` Cargo builds. It also
fails when packaged Rust code embeds a file that the `.crate` does not contain; add the
file to `package.include` in `Cargo.toml`. It cannot judge explanatory prose such as how
servers are selected, so review that by hand and record it in the PR. Never edit `--help`
to match the README; the code is the source of truth.

### Review

The project has one maintainer, so independent human review is not available. Changes to
network/TLS code, dependencies, CI and release tooling, and security policy get an
automated review and the checks listed in [docs/review-policy.md](docs/review-policy.md),
which also covers the emergency exception and the repository ruleset to apply once a
second reviewer exists. Static-analysis coverage is described in
[docs/static-analysis.md](docs/static-analysis.md).

### Pull request verification record

Before requesting review, record the exact candidate SHA, commands run,
and links to the checks that completed. Include the results of the hosted
Ubuntu checks (`Test` and `Quality`) for that SHA; they alone do not satisfy the
[review policy](docs/review-policy.md) for sensitive changes. For an applicable
full local check, record the `just ci-local` result. Use PASS, FAIL, or NOT RUN
for platform-specific checks. A Mac run does not establish native Windows
acceptance. For release candidates, follow [RELEASE.md](RELEASE.md) and link
the successful hosted run only after verifying it matches the candidate SHA.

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
5. Run `NETSPEED_BENCH_REF=main just ci-local`, then review and merge the version PR
6. Run the same workflow command again; it validates the exact `main` commit,
   tags it, and starts publication
7. Review and merge the generated formula PRs

`./scripts/release.sh <version>` is a non-mutating compatibility wrapper that
prints the canonical workflow command. Hosted validation and maintenance are
manual-only outside tag publication and the `tests.yml` run. Dependency updates are managed by Dependabot.

## Source file headers

Every Rust file starts with the SPDX identifier and copyright notice (two `//` lines).
`python3 scripts/check_spdx_headers.py --fix` adds them to new files; the script tests fail
when a tracked `.rs` file lacks them.

## Issues

Titles use the commit style: `type(scope): imperative summary`, with type one of `feat`, `fix`,
`perf`, `refactor`, `docs`, `test`, `build`, `ci`, `chore`, or `tracking` for an umbrella issue.
Use the [Task form](.github/ISSUE_TEMPLATE/task.yml) for planned work. Keep public bug and feature reports easy to submit; the maintainer adds any missing triage fields before scheduling implementation.

Put **Recommended model (manual selection)** first in actionable issues, with separate **Claude Code** and **Codex** lines, each giving the model and effort. Use **Not applicable** for an owner-only action or **Maintainer to confirm** if no recommendation is known. A recommendation does not switch a model, assign an issue, or authorize paid usage. Then include:

1. **Goal and evidence**: what problem to solve and the smallest useful evidence links.
2. **Scope and boundaries**: what to change, and what not to touch.
3. **Dependencies and ownership**: blocking issues or PRs, access, hardware and decisions, or `None known`.
4. **Acceptance criteria**: observable outcomes and required checks, with a Markdown checklist.

| Kind | Where it lives |
|---|---|
| Type | One of `bug`, `enhancement`, `documentation`, `chore` |
| Area | `ci`, `security`, `release`, `testing`, `openssf` (and `openssf: silver` / `openssf: gold`) |
| Priority | `priority: high`, `priority: medium` or `priority: low` |
| Milestone | Set only for a named outcome or an approved release; otherwise leave unset |
| Execution order | [Work queue: Now / Next (#264)](https://github.com/mapleDevJS/netspeed-cli/issues/264), not labels or milestones |

Assign one existing type and one priority during triage, plus relevant area labels. A task without a milestone is unscheduled unless it is explicitly listed in #264. If asked only what is next, recommend without starting work. When asked to take the next issue, follow the queue's order and skip closed, blocked, or already-covered work; do not pull in unrelated tasks.

### Linking and completing an issue

1. Start fully scoped assigned work from a branch connected to the issue through its **Development** area when available (CLI: `gh issue develop N --base develop --name <branch>`). Choose the correct base (`develop` for feature work); do not let a default-branch assumption change the base. Confirm the PR is linked in Development and include the issue number in the PR body. If the sidebar link is unavailable, an explicit reference still lets people follow the work.
2. Use `Refs #N` in PRs to `develop`. For partial work or pending acceptance, use only that text reference to the umbrella issue, or link a fully scoped child. `Refs` does not override a separate Development link. Before a default-branch merge, check for both linked issues and closing keywords in the final squash/merge message. Examples: Probe Stage 1 did not complete #147; an implementation merge is not the first OIDC publication for #216 or an exact-tag docs gate for #221.
3. Use a standalone `Closes #N` in a PR to `main` only when it satisfies the entire issue. This also applies to promotion and hotfix PRs. [GitHub only interprets PR closing keywords for the default branch](https://docs.github.com/en/issues/tracking-your-work-with-issues/using-issues/linking-a-pull-request-to-an-issue). Never put a closing keyword in a commit for partial work; it can close the issue later when that commit reaches `main`.
4. The existing `python3 scripts/close_shipped_issues.py <previous-tag> --release <tag>` is a **dry-run reconciliation** for older commit markers, not an automatic completion rule. Inspect each candidate for unfinished acceptance; use `--apply` only with explicit maintainer approval and no ineligible issue in its candidate list. Do not retroactively close issues just because a release shipped.

Keep the same reference-versus-resolution distinction in other repositories, but confirm their default/working branches and approval rules independently. Engineering Hub execution remains separate from GitHub issue state.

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
- `tests/probe_client_test.rs` — `--probe-url` validation, flag conflicts and failure behavior
  (the binary-level tests bind loopback sockets and run in the socket lane)
- `netspeed-probe/tests/probe.rs` — Probe endpoints and limits (socket lane)
- `scripts/probe-loopback-rehearsal.sh` — Stage 1 loopback rehearsal of the real client and
  Probe in a network namespace with traced connection attempts; run by
  the `probe-loopback` job of `.github/workflows/ci.yml`
- `scripts/test_transport_rtt_comparison.py` — unit tests for the raw-vs-HTTP RTT comparison
  script, using a fake client and no network (procedure: `docs/transport-rtt-comparison.md`)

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

Use the repository’s [commitlint configuration](commitlint.config.js) if you
validate messages locally. `just install-hooks` installs the project’s Git hooks;
it does not install Node tooling.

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
