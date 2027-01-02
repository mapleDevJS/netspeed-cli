# Architecture and Design Decisions

## Architecture Overview

The binary parses CLI arguments, builds configuration, and hands control to an
`Orchestrator`. Rust applications can use the supported `api::run_speed_test`
entry point to receive a report without CLI output or history persistence.

```text
main.rs / cli.rs / api.rs / config/
  inputs, supported entry points, and configuration
             |
orchestrator.rs / phase_runner.rs / phase_registry.rs
  lifecycle coordination and ordered phase execution
             |
phases.rs / services.rs / task_runner.rs
  phase state, injected network services, transfer lifecycle
       /                                      \
download.rs / upload.rs                servers.rs / endpoints.rs
bandwidth measurement                   discovery and protocol URLs
       \                                      /
formatter/ / result_processor.rs / output.rs / storage.rs
  report enrichment, presentation, and optional local history
             |
http.rs / progress.rs / terminal.rs / error.rs
  network, terminal, and cross-cutting support
```

## Workflow and Boundaries

`PhaseRunner` executes registered lifecycle functions in order. `PhaseContext`
carries discovered server metadata and measurement results between phases.
`task_runner::run_bandwidth_test` shares transfer setup, latency-under-load
monitoring, cancellation, and aggregation for download and upload.

`services.rs` isolates server discovery, IP discovery, and latency monitoring
behind traits. `endpoints.rs` derives canonical latency, upload, and download
URLs from server feed entries. The `api` facade is the recommended embedding
interface; lower-level modules remain public for compatibility, but are
unsupported. The crate documentation in `src/lib.rs` states the policy for
changing them.

## Server Selection and History

Production discovery uses `ServerSelector::select_reachable`. The default
service probes at most 20 distinct server URLs with five concurrent requests,
a two-second budget per candidate, and a shared four-second deadline. Two
successful, bounded latency responses are required per candidate. Valid client
coordinates narrow the shortlist geographically; otherwise candidates are
sampled across the feed. Failed probes are skipped, and an entirely failed
shortlist produces a network error.

Unknown distances use an internal infinity sentinel and serialize as JSON
`null` or an empty CSV field. Human-readable output displays `unknown`.
Metadata requests check HTTP status and reject invalid client coordinates.

History schema version 1 preserves complete reports alongside legacy summary
fields. Existing summary-only entries remain readable. Unsupported schemas
fail without overwriting the file. `FileStorage::with_path` applies to every
save, load, report write, and clear operation. Writers and clearing share a
stable sibling lock file; saves use a unique temporary file and atomic
replacement. Clearing removes primary history, backup, and corrupt recovery
copies while retaining the lock file.

## Configuration and Output

The CLI merges configuration in this order:

```text
CLI flags > config file > built-in defaults
```

Mergeable boolean CLI flags use tri-state parsing to distinguish omitted
options from explicitly enabled or disabled values.

`config::resolve` is the only way to build a configuration from flags and a file:
it takes the parsed flags and where to find the config file, and returns a usable
configuration with its messages, or the reason to stop. It also checks the rules
between options: `--source` and `--probe-url` require `--protocol http`, and the
server and Probe URLs must be valid. The orchestrator relies on this; it checks
only the share settings itself. `config::resolve` prints nothing; the CLI prints
the messages. Library runs use no config file.

Warnings raised during a transfer go through the phase's `Tracker`: the live
display holds them and prints them when it closes, runs without one print them to
stderr, and library runs print nothing.

## Separating a Run from Its Display

`presentation.rs` defines `Presentation`, the boundary between a running test and how
its non-report messages are shown: a transport fallback, a degraded phase, a failed
history save, or a discovery warning. `Presentation::Live` routes through the live
display, unchanged. `Presentation::Terminal` prints immediately, exactly as the CLI
always has. `Presentation::Captured` stores messages in a `WarningSink` instead of
printing them, so a caller with no display can inspect them once the run ends.

`Orchestrator::mode` (a `RunMode`) selects the presentation for a run: `Cli` prints and
shows a live display, matching one-shot output exactly; `Library` (`api::run_speed_test`)
prints nothing and saves no history, as documented, and discards these messages instead
of keeping them; `Captured` prints nothing but still saves history and shares if
configured, and returns its warnings through `Orchestrator::run_captured`, alongside the
result or error, and is exercised by tests rather than constructed from the CLI;
`Interactive` (`--interactive`, #325) behaves like `Captured` for history and sharing, but
additionally accepts a live-progress `Handle` per run (`Orchestrator::run_interactive`) and
captures the graded result as an `InteractiveReport` (`Orchestrator::take_interactive_report`)
for the interactive module to render itself, instead of printing anything. Every phase that
used to print directly regardless of run mode — discovery warnings, a degraded phase, a
failed history save, sharing's progress lines — now reads `Orchestrator::presentation()`
instead, so one code path serves every run mode. A failed history-comparison load stays
part of the printed report itself: it is only attempted when building that report, so it
only surfaces for a one-shot run.

The formatter modules
render structured results into human-readable and machine-readable formats;
`output.rs` dispatches output, while `result_processor.rs` enriches results.
JSON and JSONL failures use a machine-readable error envelope.

## Concurrency and Measurement

- Tokio runs asynchronous network work; the HTTP client uses HTTP/1 and
  disables gzip so transfer measurements count uncompressed network bytes.
- Downloads stream response chunks instead of buffering entire bodies.
- Four concurrent streams are used by default; `--single` selects one stream.
- Atomic counters track bytes and mutex-protected samples track interval rates.
- A background task samples latency during bandwidth phases and stops when
  transfer work completes or is cancelled.

Warm-up and byte caps, upload payload sizing, sampling limits, and the
interpretation of short or capped runs are documented in the README's
Measurement limits section.

## Methodology Version and Sharing

`methodology.rs` holds `METHODOLOGY_VERSION`, the single source of truth for the
`methodology_version` field in JSON, JSONL, CSV, history, the human-readable
footer, and shared reports. It versions `docs/METHODOLOGY.md` independently of the
crate version. `TestResult` carries it with a serde default, so history written
before the field existed still loads.

`share/` implements the opt-in `--share` feature and runs only after output and
history persistence, never during measurement. `payload.rs` builds the shared
document (optionally anonymized *before* hashing), `canonical.rs` produces the
deterministic bytes that are hashed, `sign.rs` adds an optional Ed25519 signature,
`report.rs` renders the self-contained HTML report, and `upload.rs` posts to a
user-configured result service (`docs/SHARE_SERVER.md`). Server host and ISP are
carried in a `ShareContext` rather than `TestResult`, so default output is
unchanged. Share settings are validated while the orchestrator is built, so a bad
`--share=url` fails before a test starts.

`--server-url` (hidden) replaces speedtest.net discovery with one explicit server
for benchmarks and tests; `examples/bench_server.rs` is a speedtest-compatible
fixture for it, used by `benchmarks/`.

## Netspeed Probe

`netspeed-probe/` is a separate workspace package (MIT, its own binary, tokio only) that
serves the speedtest-style paths the client already measures plus a small identity
document, under bounded connections, bytes per request, total bytes and request time.
`--probe-url` selects it explicitly: `probe.rs` validates the URL and verifies the identity
(one request), and `run_server_discovery` then hands the resulting single server to the
unchanged latency, download and upload phases. Probe mode builds its HTTP client without
redirects or proxies, skips client location and IP lookup, never falls back to
speedtest.net, and adds a `probe` object to the result. Plain `cargo build`/`install` still
build only `netspeed-cli` (`default-members`). Stage 1 is verified on one machine over
loopback by the `probe-loopback` job of `.github/workflows/ci.yml`; a two-machine stage is separate work.

## Interactive Session

`--interactive` (#325, `docs/adr/0001-opt-in-interactive-session.md`) opens a full-screen
Ratatui session instead of running once and exiting. It is a second renderer by deliberate
design, not an extension of the one-shot live display: `interactive/terminal.rs` enters raw
mode and the alternate screen via `ratatui::try_init()` (which also installs a panic hook
that restores the terminal before any panic), and a `Drop` guard restores it on ordinary
exit; a Unix termination signal is folded into the same event loop that handles `Q`, so it
also exits through that one `Drop`. `interactive/app.rs` is a pure, terminal-independent
state machine (`Idle` / `Running` / `Finished`, plus a help overlay) driving what a key
press means, unit-tested without a terminal at all. `interactive/render.rs` draws it,
reusing `live::render_frame` for the running view and `formatter::cards::render` for the
finished view — the same renderers the one-shot run uses — so this module owns no card or
progress layout logic of its own; below 80x24 it substitutes an "enlarge the terminal"
message while a run already in progress keeps going in the background. Each run publishes
its progress to a `live::Handle` the interactive module owns directly (`LiveSink::External`,
alongside one-shot's own `LiveSink::Owned(Session)`), run as a cancellable `tokio::spawn`ed
task so `Esc`/`Q` can `abort()` it the same way one-shot cancellation already works
(`interrupt.rs`). The one-shot live display is unaffected: it still renders to its own
non-alternate-screen TTY writer, unchanged.

## Testing and Quality Gates

- Unit tests cover pure functions, serialization, and measurement algorithms.
- Integration tests use `wiremock`; socket-binding suites run in a dedicated
  CI lane.
- Criterion benchmarks cover bandwidth calculations, distance, formatting,
  and validation. Regression comparisons run for main-targeting pull requests
  and manual dispatches.
- `benchmarks/` compares measured throughput with `iperf3` on a controlled
  link; see `benchmarks/README.md`. It is a manual suite, not a CI gate.
- CI checks formatting, Clippy, tests, docs, package contents, generated docs,
  dependency policy, and the Rust 1.86 minimum supported version. Coverage
  enforcement runs on main-targeting pull requests and manual dispatches.

## Module Responsibilities

| Module | Responsibility |
|---|---|
| `api.rs` | Supported quiet library entry point returning a test report |
| `cli.rs`, `config/` | CLI parsing and three-tier configuration merge |
| `orchestrator.rs` | Workflow setup, dependencies, output and storage policy |
| `phase_runner.rs`, `phase_registry.rs` | Ordered phase registration and execution |
| `phases.rs` | Phase context and lifecycle implementations |
| `services.rs` | Network service interfaces and default implementations |
| `task_runner.rs` | Shared download/upload measurement lifecycle |
| `download.rs`, `upload.rs` | Transfer-specific bandwidth operations |
| `servers.rs`, `endpoints.rs` | Server discovery and canonical endpoint derivation |
| `probe.rs` | `--probe-url` validation and Netspeed Probe identity check |
| `formatter/`, `result_processor.rs`, `output.rs` | Result enrichment and output |
| `formatter/card_view.rs` | Bordered-card rendering shared by the card report and the live display |
| `storage.rs`, `history.rs` | Storage interfaces and file-backed history |
| `methodology.rs` | Methodology version constant and `--methodology` text |
| `share/` | Opt-in result sharing: payload, canonical hash, signature, HTML report, upload |
| `http.rs`, `http_client.rs` | HTTP client settings and abstraction |
| `types.rs`, `error.rs` | Shared data types and error model |
| `live.rs`, `progress.rs`, `terminal.rs`, `theme.rs` | Scoped live renderer, progress feedback, terminal capabilities, and styling |
| `presentation.rs` | The boundary between a run and its display: live, terminal, or captured |
| `interactive/` | Full-screen interactive session (`--interactive`): terminal lifecycle, key-handling state machine, and rendering built on `live.rs` and `formatter/cards.rs` |

## Key Dependencies

| Dependency | Purpose |
|---|---|
| `clap` | CLI parsing, shell completions, and help generation |
| `reqwest`, `rustls` | Async HTTP and TLS |
| `tokio` | Async runtime |
| `serde`, `serde_json`, `csv`, `quick-xml`, `toml` | Data formats and configuration |
| `jiff` | Date and time support |
| `indicatif`, `owo-colors`, `console` | Terminal progress, inline rendering, and styling |
| `thiserror` | Typed error definitions |
| `sha2`, `ed25519-dalek` | Content hash and optional signature for shared results |
| `ratatui` (crossterm backend only) | Full-screen rendering for the interactive session (`--interactive`, #325); pinned to 0.30.0, see `docs/adr/0001-opt-in-interactive-session.md` |
| `wiremock`, `criterion`, `proptest` | Network, performance, and property testing |
| `vt100` (dev) | Reconstructs the interactive session's on-screen text from raw terminal output in PTY tests |
