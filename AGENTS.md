# netspeed-cli

Rust CLI for testing internet bandwidth via speedtest.net. Published via Homebrew and Cargo.

## Key Docs

- `README.md` — Installation and usage
- `CONTRIBUTING.md` — Contribution guidelines
- `SECURITY.md` — Security policy
- `docs/architecture.md` — System design
- `HOMEBREW_PUBLISHING.md` — Release process for Homebrew

## Documentation impact

When behavior changes, update its documentation in the same PR. Check README/help for public options and defaults, methodology and examples for measurement or output changes, and CHANGELOG for user-visible changes. Explain any unaffected documentation in the PR rather than editing it just to satisfy a check.

## Commands

```bash
cargo build          # Build
cargo test           # Run tests
cargo clippy --all-targets --all-features -- -D warnings  # Lint (mirrors CI)
cargo fmt --check    # Format check
just lint            # Format + clippy (mirrors CI exactly)
just qa              # Native QA: fmt + clippy + tests + docs + package + deny
just ci-local        # Native full QA + local Ubuntu workflow jobs
just install-hooks   # Install pre-push hook (fast `just qa` for code pushes; `just ci-local` for gate changes)
netspeed-cli         # Run speed test
```

## Pre-Push Hook

The pre-push hook validates the clean checked-out candidate before every push: `just qa` (fast native gate) for code changes, `just ci-local` for changes to the gate itself or when `NETSPEED_FULL_GATE=1`, and light checks for docs/tooling. Run `just ci-local` on the candidate before merging a PR. Install once per clone with `just install-hooks`. Repository workflow files are manual-only outside tag publishing and the light Ubuntu `tests.yml` (`cargo test` on pushes and PRs to develop and main). Hosted default CodeQL is a separate setting. Local Linux and native checks do not establish Windows acceptance.

## Commit and PR attribution

Follow [AI-assisted contributions](CONTRIBUTING.md#ai-assisted-contributions).
On authorized changes, do not add a model or tool as `Co-authored-by:` just
because it generated text, wrote code, or reviewed the diff. Keep actual human
co-authors, genuine automation identities, and required notices. For substantial
AI assistance, record the tool and its role in the PR verification record;
do not claim the maintainer reviewed or approved work unless that happened.
Do not rewrite published history to change the Contributors list.

## Architecture

- **Language**: Rust
- **Distribution**: Homebrew (macOS/Linux), Cargo
- **API**: speedtest.net servers
- **Metrics**: Latency, peak speeds, jitter, connection quality rating

## graphify

This project has a graphify knowledge graph at graphify-out/.

Rules:
- Before answering architecture or codebase questions, read graphify-out/GRAPH_REPORT.md for god nodes and community structure
- If graphify-out/wiki/index.md exists, navigate it instead of reading raw files
- After modifying code files in this session, run `graphify update .` to keep the graph current (AST-only, no API cost)
