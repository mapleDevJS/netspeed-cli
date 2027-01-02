# Terminal UI implementation and verification

See the [per-category scorecard](terminal-ui-scorecard.md), [native acceptance checklist](terminal-ui-native-acceptance.md), and [usability study protocol](terminal-ui-usability-study.md) for current evidence gates and unverified outcomes.

## Interactive session (Ratatui): 2027-01-02

`--interactive` (#325) opens a full-screen session, built on
[ADR 0001](adr/0001-opt-in-interactive-session.md)'s decision to use Ratatui (0.30.0,
pinned; crossterm backend only, `default-features = false`) instead of extending the
one-shot live display — a deliberate second renderer, not a replacement. The one-shot run
is unchanged: it keeps its own TTY writer and still never uses the alternate screen, which
`actual_binary_static_modes_emit_no_live_terminal_controls` and the other existing PTY
tests continue to confirm unmodified.

The interactive renderer is a simplification by design: it forces the card report's
`Theme::Monochrome` before drawing it (and the live display's own frames are already
ANSI-free plain text), so Ratatui's `Paragraph` never has to interpret color escapes it
cannot parse; a modest border/accent color, or none under `NO_COLOR` or a monochrome
theme, is the only styling Ratatui itself applies. `PREFER_REDUCED_MOTION` lengthens the
redraw tick from 100ms to 1s rather than removing animation entirely, matching the
simplification already in place for the one-shot live display.

| Check | Result |
|---|---|
| `cargo test --lib interactive::` | PASS: 25 tests — the `app` key-handling state machine (every key in every screen, including the help overlay and Ctrl+C), `render` (enlarge gate, idle/running/finished/help content via a `TestBackend`), and `check_capable`'s refusal rules, all without a terminal. |
| `cargo test --lib` | PASS: 1,095 passed, 31 ignored (sockets), no regressions elsewhere. |
| `cargo test --test pty_lifecycle_test` (local PTY enabled) | PASS: 12 tests, including four new ones — run, cancel, rerun, resize below/above 80x24 with the background run left going, terminal restore and exit code on quit, and on `SIGTERM`. Raw escape bytes are not matched directly: Ratatui only rewrites cells that changed since the previous frame, so literal text can arrive split across a cursor jump even though a real terminal still shows it intact; these tests replay the captured bytes through a `vt100::Parser` (dev-dependency) and assert on the reconstructed screen instead. |
| `just lint` (fmt + clippy) | PASS. |
| `just qa` | PASS except `generated-docs`, which compares against the last commit and is expected to report a diff until this change itself is committed. |
| `cargo deny check` | PASS (advisories, bans, licenses, sources) after two additions: `Zlib` to the license allowlist (`foldhash`, transitive via `ratatui-core` → `lru` → `hashbrown`; OSI-approved, FSF-free), and a documented advisory ignore for `RUSTSEC-2026-0009` against `time` 0.3.45 (transitive via `ratatui-widgets`'s unused `calendar` module; the fix needs Rust 1.88, above this crate's 1.86 MSRV). |
| `rustup run 1.86 cargo check --locked` | PASS: MSRV unaffected: Cargo resolves the whole new dependency tree (crossterm 0.29, ratatui-core/widgets/crossterm 0.1.0/0.3.0, etc.) to 1.86-compatible versions. |
| Windows Terminal | NOT RUN: no Windows environment available in this session. |
| Release binary size (`cargo build --release --bin netspeed-cli`, macOS arm64) | 7,090,720 → 7,449,424 bytes (+350.3 KiB, +5.06%), compared against the same commit without this change (`git stash` / `git stash pop` around the two builds). |

Not yet covered by an automated test: a genuine process panic restoring the terminal.
`ratatui::try_init()`'s panic hook is upstream, widely used behavior, not code this change
adds; the termination-signal and ordinary-quit paths this change does add are both covered
above.

## Live cards and progress bar: 2027-01-01

The live display now shows the same Latency, Download and Upload cards as the
final report, a thin progress bar, and a phase-elapsed/total-time/transferred
line, in place of the previous single-line transfer summary (#322). Card
rendering (`boxed`, `card_lines`, `Card`, `Paint`, `Direction`) moved into a
shared `card_view.rs` used by both the final report and the live display; the
existing `formatter::cards` test suite was re-run unchanged after the move and
still passes, confirming the refactor altered nothing about the final report.

| Check | Result |
|---|---|
| `cargo test --lib live::` | PASS: every density (minimal/compact/standard/expanded) still fits its row budget, no frame contains an unmatched box-drawing border, no frame contains an ANSI escape, byte-unit and wide-character fixtures unchanged. |
| `cargo test --lib formatter::cards::` | PASS: unchanged after the `card_view` extraction. |
| `cargo test --lib progress::` | PASS: unchanged; `Tracker::publish` now also forwards its progress fraction to the live display. |
| `cargo test --test pty_lifecycle_test` | PASS (run with local PTY and port binding enabled): resize, `Ctrl+C`, discovery failure, static fallback, and scrollback-retention cases are unaffected. |
| `just ci-local` | PASS: every stage green, including `msrv`, both socket lanes, coverage, and 27 benchmarks compared with 0 regressions. |

Progress-bar and "of Ns" total are shown only when the active transfer phase has
a real target: a `--duration` run measures the fraction from phase-elapsed time
against that duration, and the default byte-capped run measures it from bytes
transferred against the cap. An `--unlimited-bytes` run has no target at all, so
neither the bar nor a total time is shown — showing either would misrepresent a
test with nothing to reach. This has automated coverage (`live::tests`) but no
native terminal observation yet; see the [native acceptance
checklist](terminal-ui-native-acceptance.md).

## Plain report and profile attribution: 2026-12-13

The static ASCII report now labels ping latency, download speed, and upload
speed explicitly, includes the reason when a phase is skipped, and identifies
the profile used for grades and interpretation. Automated rendering tests cover
those labels, skipped versus measured-zero values, plain ASCII output, and the
profile interpretation label. This improves the screen-reader text sequence but
does not establish native VoiceOver acceptance.

The candidate was a dirty worktree containing earlier edits as well as this
change; the baseline commit alone does not identify the tested source.

| Check | Result |
|---|---|
| Focused renderer/output strategy tests | PASS: 21 tests. |
| Full Rust suite | PASS: 1,162 passed, 35 ignored across 12 suites; local socket access was enabled for PTY and fixture tests. |
| Formatting, strict Clippy, rustdoc warnings, and Rust 1.86 check | PASS. |
| Offline package verification | PASS: 142 files; existing yanked-lockfile warnings remain. |
| Python tooling tests | PASS: 42 tests. |
| Workflow lint | PASS. |
| Coverage gate | PASS, including the 83% line threshold and loopback fixture suites. |
| Local benchmark comparison | PASS: 27 compared, 6 ignored, zero regressions against the checked-out `main`. |
| Cached `cargo deny` | PASS for advisories, bans, licenses, and sources after the URL update; duplicate and yanked dependency warnings remain. |

The publication dry run could not reach crates.io because DNS resolution for
`index.crates.io` failed. `just ci-local` could not start because Docker was not
running. The generated completions and man page regenerated byte-identically,
but `check-generated-docs.sh` reports the pre-existing tracked differences from
`HEAD` in this dirty worktree. Native VoiceOver, Windows Terminal, and
participant acceptance remain owner tasks recorded in the
[native acceptance checklist](terminal-ui-native-acceptance.md).

## Current implementation

### Architecture decision

The selected approach is a hybrid: one scoped inline live renderer followed by
a persistent report, built with the existing console and theme infrastructure.
Measurement callbacks publish only a bounded presentation snapshot; result and
machine-output writers remain separate. No alternate screen or input loop is needed.

| Approach | Suitability for this CLI |
| --- | --- |
| Modernize existing progress bars | Small dependency cost, but competing bars and report messages need centralized ownership. |
| Ratatui with a terminal backend | Structured widgets and test buffers are attractive; adds a renderer/backend dependency and lifecycle integration for this small observational display. Not selected for the one-shot run (below), which keeps its own renderer and never uses the alternate screen; the opt-in interactive session (`--interactive`, #325) later selected Ratatui for exactly that lifecycle integration — see [ADR 0001](adr/0001-opt-in-interactive-session.md) and the entry below. |
| Hybrid using existing console | Selected for the one-shot run: bounded live frames, pure layout tests, ordinary scrollback, existing cross-platform support, and no new locked package. |

Design references reviewed were [hyperfine](https://github.com/sharkdp/hyperfine)
for concise completed measurement reports,
[fastfetch](https://github.com/fastfetch-cli/fastfetch) for readable contextual fields,
[oha](https://github.com/hatoo/oha) for live measurement feedback,
[btop](https://github.com/aristocratos/btop) and
[bottom](https://github.com/ClementTsang/bottom) for grouping metrics and histories,
and [Lip Gloss](https://github.com/charmbracelet/lipgloss) for consistent styling.
These are design references, not code or branding dependencies. Fullscreen monitor
interaction is unnecessary for an automatic, finite test.

The CLI phase context owns a scoped inline dashboard. A dedicated worker refreshes
stderr at 10 Hz and clears its temporary rows before the persistent report. The
dashboard displays phase, elapsed time, measured rate, collected sample history,
transferred data, and available connection context. Terminal dimensions are checked
on refresh and each line reserves the final column against wrapping.

Four density modes use both dimensions: minimal below 50 columns or 5 rows,
compact below 75 columns or 7 rows, standard below 110 columns or 9 rows,
and expanded otherwise. Charts retain at most 16, 32, or 48 glyphs in the latter
three modes. Completed download results remain visible during upload where space
permits. Explicit run and transfer states distinguish completed, skipped, failed,
interrupted, pending ("waiting"), and unavailable values, including successful zero
throughput.

Since #322 the live display also shows the same three cards as the final report
(Latency, Download, Upload — never graded, since a grade is only meaningful once
the run ends), built from shared card-rendering primitives in
[`card_view.rs`](../src/formatter/card_view.rs) so the two stay visually consistent.
At standard and expanded density the cards are bordered boxes; at compact density,
or whenever the frame's height budget is too short for boxes, they fall back to
the same plain-line form the final report uses below 12 rows, so every state is
still shown as text at every size. A thin progress bar and a phase-elapsed time
line appear below the cards while a transfer runs: the bar and the "of Ns" total
only appear when the phase actually has a fixed target — a `--duration` run measures
the fraction from wall-clock time, and the default byte-capped run measures it from
bytes transferred — and both are omitted for an `--unlimited-bytes` run, where no
total exists to measure against and showing one would be misleading. Blocks (header,
cards, chart, bar/time, context) are assembled by priority and a block is only ever
included whole, never truncated mid-card, so a short terminal drops detail from the
bottom instead of splitting a box border.

The implementation reuses console, the existing rate formatter, and existing
themes. It reuses libc, already present in the lockfile, as a Unix runtime dependency for a separate nonblocking terminal descriptor. It adds no new package to the dependency graph. Sample publication uses a nonblocking lock and
retains at most 48 display samples in a `VecDeque`, avoiding front-shifts as new
samples arrive. Statistical sample collection remains in the measurement state.
The chart identifies its horizontal sequence as samples. Publications carry a
sequence number and timestamp. A dropped publication leaves a gap, and rendering
works from a cloned snapshot outside the publication lock.

Discovery, transfer, and IP warnings are buffered during live rendering and emitted after
cleanup. The buffer retains 32 messages and reports the number of further messages.
The legacy transfer renderer has a drop guard that stops and joins its worker on
success, failure, and cancellation. Transfer duration is captured before cleanup.

Since #320 the default is the card report (`dashboard` format), built in
[cards.rs](../src/formatter/cards.rs) by a pure function of the result, width and height. Cards stand
side by side from 77 columns, stack below that, and become plain lines under 20 columns of card space
or 12 rows. Unit tests cover those widths and heights with long and wide server names; it has no native
terminal observation yet.

Detailed output keeps the previous report. Its pure builder supports width
and height inputs and writes the completed report in one stderr operation. Speeds,
peaks, skipped phases, measured latency, loss, load latency, bufferbloat, variation,
completion timestamp, server context, and interpretation appear when available.
Short histories produce at most one chart glyph per collected sample. Historical
phase metadata is authoritative for skipped results. Jitter and packet loss remain
visible when ping is unavailable. The terse minimal format converts rates for
--bytes. The detailed --minimal report converts display glyphs and server
text to ASCII, using ? for unsupported characters. Compact sections omit the
former fixed-scale gauge and retain text ratings.

## Audit fixes

- Moved terminal rendering away from bandwidth sampling and restored ordered sample bookkeeping.
- Fixed worker lifetime on errors and cancellation and excluded shutdown time from reported transfer duration.
- Reused byte-aware formatting for detailed speed and peak output and corrected byte conversion in the terse minimal format.
- Corrected live-mode selection for explicit-format precedence and static minimal output.
- Removed the fixed-scale gauge from compact speed sections.
- Made the default detailed ASCII report use plain display characters.
- Preserved historical skipped-phase metadata and independently available health metrics.
- Reserved terminal width in report output and added complete report width checks.
- Corrected A+ header wrapping found in actual 40-column PTY capture inspection; grade-aware allocation is tested across every grade and theme with equal-width border assertions.
- Restored health diagnostics after consolidating detailed and dashboard output.
- Replaced four existing unsupported let-chain expressions to make the locked build compile on Rust 1.86.
- Removed bidirectional override/isolate controls and Unicode line separators from untrusted terminal-facing text.
- Added C1 and ESC-prefixed terminal string-control coverage after a regression check showed that OSC payload text survived the previous sanitizer.

## Implementation files

- The scoped renderer and terminal backpressure handling live in [live.rs](../src/live.rs), coordinated through [phases.rs](../src/phases.rs) and [orchestrator.rs](../src/orchestrator.rs).
- Measurement publication and cleanup are implemented in [progress.rs](../src/progress.rs), [bandwidth_loop.rs](../src/bandwidth_loop.rs), and [task_runner.rs](../src/task_runner.rs).
- Report construction, interpretation, ASCII conversion, and machine-output writer tests are in [formatter](../src/formatter/).
- Warning routing uses [services.rs](../src/services.rs) and [servers.rs](../src/servers.rs). Interruption uses [interrupt.rs](../src/interrupt.rs) and [main.rs](../src/main.rs).
- Deterministic terminal lifecycle regressions are in [pty_lifecycle_test.rs](../tests/pty_lifecycle_test.rs), with progress microbenchmarks in [core_benchmarks.rs](../benches/core_benchmarks.rs).

## Verification performed

Verification ran on macOS ARM64 and in a disposable Linux ARM64 container. Commands using local HTTP fixtures required
loopback access outside the restricted sandbox.

- Formatting, strict all-target Clippy, and diff whitespace checks passed.
- The 2026-11-20 macOS run is recorded as 976 library tests passing and 17 ignored here; the native-acceptance record lists 975 for that date. Treat that historical count as unreconciled. The first 2026-11-21 rerun passed 978 library tests; the latest passed 979 with 17 ignored, all integration suites, and 79 doc tests. The earlier Linux full run passed 969 library tests, its integration suites, and 79 doc tests.
- All seven macOS PTY tests passed, including discovery HTTP failure cleanup, short height, resizing, actual-binary interruption with stdout piped, explicit-format precedence over legacy flags, and nine static-mode configurations. The earlier Linux lifecycle run passed its four-case PTY suite.
- Complete report width assertions passed at 40, 60, 80, and 120 columns and heights 4, 8, and 24, across dark, light, high-contrast, and monochrome themes.
- Explicit socket suite passed 5 socket regressions, 2 mock-network tests, 5 upload/fetch tests, and 3 end-to-end tests.
- Locked Rust 1.86 check and optimized release build passed.
- Rustdoc with warnings denied and 31 Python tooling tests passed.
- Local packaged-source verification passed with `cargo package --locked --offline --allow-dirty`, including its package build verification. The archive contained 133 files (about 283.8 KiB compressed), including the renderer, interruption module, and PTY tests. `--allow-dirty` preserved the uncommitted candidate; no publication was performed.
- Cargo-deny passed advisories, bans, licenses, and sources using the cached database, with dependency-duplication warnings.
- A subsequent `cargo deny --locked check` with advisory fetching enabled also passed all four checks. The existing duplicate-dependency warnings remain warnings, not failed policy checks.

An actual 80-column PTY capture was inspected. It showed live transfer rates and
sample glyphs followed by the persistent report. The capture used a local HTTP
fixture, so its throughput values describe loopback behavior. This provides text
inspection evidence. Native terminal screenshots remain unverified. Linux checks are recorded below.

## Design evidence

Two deterministic render variants were inspected with identical 80 Mb/s, stall,
recovery, transferred-byte, and Unicode server fixtures.

The minimal view uses two rows.

```text
  Download  1.0s
  80.00 Mb/s
```

The diagnostic view reveals the collected samples and connection context.

```text
  Download  1.0s
  80.00 Mb/s
  █▁ ▅ samples
  976.6 KB transferred
  Download measuring   Upload pending
  東京 Test Server
```

The diagnostic view is selected where dimensions permit it. The minimal view is
the small-height fallback. These buffer variants were inspected during completion
work after the initial renderer existed; prototype selection was therefore a
retrospective comparison rather than the requested pre-implementation gate.

## Further contract and failure verification

The first PR #86 CI run exposed two test-harness issues not covered by the earlier
local environment: inherited `CI=true` correctly disabled live rendering inside
the fixture, and Linux's const winsize pointer for `openpty` triggered strict
Clippy on a mutable reference required by macOS's signature. The PTY launcher now
removes inherited CI/reduced-motion settings before applying each explicit
fallback-case override, and passes a raw winsize pointer compatible with both
platforms. The full macOS suite and all seven PTY cases passed with both settings
enabled on the parent process. Production CI fallback behavior is unchanged.
The initial CI matrix cancelled Windows and macOS after the Linux failure; those
cancelled jobs are not recorded as platform passes.

The corrected instrumented suite, including the explicit socket suites, passed
locally with 90.27% line coverage against the existing 83% gate. Reading profiles
from Homebrew Rust 1.100 required matching Rust 1.100 LLVM utilities: the initially
selected Rust 1.95 utilities rejected their raw-profile version. Matching tools
resolved this verification-tool mismatch; the default toolchain and declared
Rust 1.86 minimum were not changed.

The interruption helper exposes a named Interrupted error. The supported
result-returning embedding facade retains its existing interface. It is handled by the
existing CLI interruption path and preserves exit status 130.

The actual release binary was interrupted while a local proxy held discovery
traffic. It returned 130, emitted Interrupted. on stderr, left stdout empty, and
produced no final report. The proxy prevented external speed-test traffic. This check is now an automated
PTY regression. It also exercises an explicit dashboard format overriding the
legacy --json flag, with stdout piped and stderr attached to a terminal. A second
actual-binary regression covers minimal, quiet, no-live-ui, JSON, JSONL, CSV, dumb
terminals, CI, and reduced motion and asserts that live controls are absent.

The serialized type definitions match HEAD. JSON and JSONL now share an internal
writer function, and CSV has an internal writer function, while the existing
public entry points keep their signatures and stdout behavior. Fixed-value
contract tests assert every JSON field and value, JSONL single-line output, and
exact CSV header and row bytes, including the existing header behavior. Formatter
and integration tests passed.

The summary tests in [`verdict.rs`](../src/formatter/verdict.rs) cover every profile,
good and poor results, packet loss, latency under load, skipped and missing phases,
Probe runs and invalid values. The wording rules are in the
[methodology](METHODOLOGY.md#plain-sentence-summary).

A deterministic bandwidth replay compared hidden and live publication paths. Both
produced the same statistical samples, peak, and byte count, including stalls.
Publication under a deliberately held presentation lock returned without blocking.
The display history remained bounded at 48 entries. Rendering holds no model lock
during terminal I/O. Timestamp gaps above two sampling intervals appear as chart
gaps, and width reduction preserves the newest chart values.

## Performance evidence and platform limits

The progress benchmark review also found that hidden legacy progress bars were
starting indicatif timer threads despite having no visible draw target. Both
tracker constructors now enable steady ticks only for visible bars. A regression
probe observes actual indicatif tick callbacks and verifies that all hidden
constructor paths accept synchronous manual ticks; indicatif suppresses those
when a background ticker is installed. This requires no timing sleeps or OS
thread-count sampling. The full suite, strict Clippy, release build, Rust 1.86
check, and all three progress benchmarks passed after this change. The benchmark
callback timings exclude fixture construction, so they do not quantify the
removed timer-thread startup cost.

The final four-density renderer built 10,000 diagnostic frames in 25.31 ms
(2.53 microseconds/frame) and published 100,000 updates in 6.92 ms
(69 ns/publication). This includes the completed-transfer overview. The previous
release-mode fixture built 10,000 diagnostic frames in 10.47 ms and published
100,000 samples in 4.11 ms on macOS ARM64. A noisier run took 27.80 ms for the
frames. These correspond to roughly 1.05–2.78 microseconds per frame and 41–45 ns
per publication in the measured runs. At a 10 Hz refresh ceiling this frame-build
cost is small, while terminal write costs depend on the terminal.

The standalone deterministic workload used 0.01 seconds user CPU, 0.00 seconds
system CPU, and 4,177,920 bytes maximum resident memory according to macOS time.
These figures include the test harness. They do not isolate renderer allocation
counts or native terminal I/O costs. The hot publication path reuses its allocated
history, and terminal writes occur after releasing the model lock.

A macOS leaks run of the standalone release renderer workload reported 190 live
allocations totaling 13 KB at exit and zero detected leaks. The tool restricted
object inspection because the executable lacked debugging entitlements. This is
whole-process allocation evidence rather than per-frame allocation accounting.

A follow-up optimized test-harness run on macOS ARM64 measured 10,000 frame
builds at 33.71 ms (3.37 microseconds per frame), 100,000 hidden publications
at 1.318 ms, 100,000 live publications at 5.637 ms, and 100,000 contended
publications at 0.621 ms. The hidden path includes its own coalescing mutex;
the observed live-path difference was about 43 ns per callback in this run.
The contended case verifies fast sample dropping rather than queued work. These
single-run numbers exclude terminal I/O and allocation counting and do not
establish zero impact on a real network test.

Live terminal-write failure stops drawing, attempts temporary-row cleanup, and
queues a static fallback notice while measurements continue. Output initialization
failure uses the existing fallback path. All work is local.

On Unix, live output opens the actual stderr terminal using a separate nonblocking
descriptor. The original stderr descriptor retains its flags. A full-PTY-buffer
test passed, returning WouldBlock while the original flags remained unchanged.
The renderer then stops live drawing and queues its fallback notice. If reopening
the terminal fails, the CLI uses static output without starting legacy spinners
or a transfer rendering worker.

Linux ARM64 verification passed in the existing Docker environment. The final
dependency graph passed the Rust 1.86 production check, and stable passed the full
library, integration, PTY, and doc-test suites. The explicit socket suites also
passed. The first test build attempted Rust 1.86 and found that the existing
wiremock 0.6.5 development dependency requires newer let-chain syntax. Production
checks therefore use 1.86 and tests use stable, matching the repository CI split.
A parallel linker run exceeded the Docker VM's 2 GB memory limit; a single-job
retry passed. A verification-copy omission of the checked-in completion files was
corrected before the successful full run.

The unused crossterm dependency was removed after source inspection confirmed it
had no callers. The console renderer and existing compatibility APIs supply the
remaining terminal functionality.

Native Windows checks, screen-reader interaction, and terminal screenshots remain
unverified. The [native acceptance runbook](terminal-ui-native-acceptance.md)
provides commands, candidate recording, pass criteria, and an unexecuted results
matrix for those checks. No Windows execution environment is available here. Windows retains
the console backend, and its blocked-console behavior requires native acceptance. A permanently blocked
original stderr stream can still block ordinary final-report or diagnostic writes,
as with other synchronous CLI output. The Unix live worker itself uses nonblocking
writes and releases the terminal during cleanup. The tested workload establishes
deterministic sampling equivalence and bounded publication, but cannot establish
zero impact on arbitrary network tests or terminals.

Windows cross-compilation was also not executed: the installed Rust target is
macOS ARM64 only, and this host has neither a Windows compiler/SDK nor a MinGW
cross compiler. Installing a Rust target alone would not supply the native tools
needed by the TLS dependencies. This is a tooling limitation, not a failed Windows
build or a native Windows acceptance result.


The final checks emitted an existing manifest warning about homepage duplicating
repository and sandbox-related Xcode cache diagnostics. The checks completed
successfully. The latest output-selection, ASCII, partial-result, lifecycle, density-mode, and actual-binary
regressions were verified on macOS after the Linux core verification described
above.

Follow-up score-improvement work added strict C1/ESC terminal-sequence tests,
the [scorecard](terminal-ui-scorecard.md), and the
[usability study protocol](terminal-ui-usability-study.md). The latest package
verification included these files: 135 files, 287.8 KiB compressed. An isolated
local install smoke test ran `--version` and `--help` successfully. The full
`just qa` recipe itself exits at packaging because it rejects an intentionally
dirty worktree; the package passed separately with `--allow-dirty`.
