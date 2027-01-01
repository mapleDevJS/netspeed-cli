# Native terminal UI acceptance

Use this checklist with the implementation and automated evidence in
[terminal-ui-verification.md](terminal-ui-verification.md). Native execution is
still pending. Automated buffer and PTY checks do not establish screen-reader
behavior, native Windows console behavior, or visual contrast.

## Record the candidate

Record the date, OS, terminal application/version, shell, Rust version, font,
theme, terminal dimensions, and whether a screen reader is running. Record the
commit and working-tree changes. A commit identifier alone does not identify a
candidate when the worktree is dirty.

```sh
git rev-parse HEAD
git status --short
git diff --stat
rustc --version
cargo build --release --locked
```

Save `git diff --binary` to a patch outside the repository. Keep the patch and
copies of untracked implementation files with the evidence;
`git diff` omits untracked files. Keep captures outside the repository or remove
them from the worktree after collecting them. Build on the native platform being
tested. Use stable for development-dependency tests; production compilation also
needs the declared Rust 1.86 check described in the verification record.

## Repeatable automated checks

On Unix, run the local HTTP/PTY fixtures without external speed-test traffic:

```sh
cargo test --locked --test pty_lifecycle_test -- --nocapture
```

The suite covers successful discovery and transfers, resizing, short terminals,
HTTP discovery failure, interruption, stream separation, and static modes. It is
Unix-only. A Windows run that reports zero tests for this target is not a pass
for Windows lifecycle acceptance.

For deterministic buffer and interpretation checks on every platform:

```sh
cargo test --locked --lib live::tests
cargo test --locked --lib formatter::
```

These tests cannot replace observing the native terminal. On Windows the Unix
nonblocking-descriptor test is unavailable by design.

## Native observation

Run the built executable directly in the terminal: `./target/release/netspeed-cli`
on macOS/Linux or `.\target\release\netspeed-cli.exe` in PowerShell. These commands
perform real network measurements and use the existing history behavior. Inspect
appearance and lifecycle rather than expecting deterministic speed values.

| Check | Pass criteria | Result |
| --- | --- | --- |
| Default invocation | Inline dashboard appears automatically; discovery, latency, download, and upload are clear. | NOT RUN |
| Card report | Plain run: three cards side by side at 80 columns and stacked at 60, borders aligned, blue download and orange upload readable on the terminal's background. | NOT RUN |
| Live cards and progress bar | During download and upload the live display shows the same three cards as the final report (no grade), a thin progress bar, and elapsed/transferred data; the bar and "of Ns" are absent with `--unlimited-bytes`. | NOT RUN |
| 40, 60, 80, 120 columns | Primary rate stays readable; no horizontal overflow or broken borders. | NOT RUN |
| Short window | At 4 and 8 rows, live content degrades safely and final results remain accessible in scrollback. | NOT RUN |
| Resize during transfer | Shrink and expand repeatedly; no panic, displaced diagnostic output, or loss of completed results. | NOT RUN |
| Successful completion | Temporary rows clear; exactly one final report remains; prior scrollback is retained. | NOT RUN |
| Ctrl+C | Interrupt during discovery and during transfer; prompt returns, cursor is visible, no success report appears, exit status is 130. | NOT RUN |
| Static fallback | Repeat with `--no-live-ui`; output remains readable without animated frames. | NOT RUN |
| Monochrome and reduced motion | Repeat with `NO_COLOR=1`, `PREFER_REDUCED_MOTION=1`, and monochrome theme; labeled values and states remain visible. | OBSERVED in Warp transcript; no visual screenshot or dimensions recorded. |
| Themes | Check dark, light, high-contrast, and monochrome; values, labels, and chart remain distinguishable. | NOT RUN |
| Partial tests | `--no-upload` and `--no-download` clearly identify skipped measurements; no successful zero is substituted. | NOT RUN |
| Units | `--bytes` consistently changes live and final rate units. | NOT RUN |
| VoiceOver | Deferred by scope decision. The project makes no VoiceOver support claim; the report remains ordinary plain terminal text. | DEFERRED; no native acceptance claimed. |
| Windows console | Native Windows Terminal completes and interrupts safely; terminal state and prompt remain usable. | NOT RUN |

Check exit status immediately after interruption using `echo $?` in a POSIX shell
or `$LASTEXITCODE` in PowerShell. Use `--help` for supported theme names and flags.
Do not infer Windows safety from Unix PTY results.

For stream separation, run the native command with stdout redirected and stderr
still attached to the terminal. The live UI should remain visible. With
`--format json`, `--format jsonl`, or `--format csv`, stdout should contain only
the selected machine format and there should be no live rendering. Parse the
JSON/JSONL output with a JSON parser; compare CSV against the existing contract,
including its historical header behavior.

## Evidence and decision

For each row, record PASS, FAIL, or NOT RUN with terminal dimensions, exact command,
exit status, and a capture or observation. Save actual screenshots at representative
widths and both light and dark backgrounds. Preserve interruption and resize
observations separately from successful completion. Redact public IP or server
metadata before sharing captures.

A failure requires a reproducible report and a regression fix before acceptance.
An unavailable platform remains NOT RUN. Do not translate unobserved cases into
passes or use cross-compilation as proof of native terminal behavior. No commit,
push, package publication, or release is part of this checklist.

## Owner handoff

The static report now uses explicit metric labels and names the profile behind
grades and interpretation. VoiceOver acceptance is deferred for now; keep the
plain report behavior and make no VoiceOver support claim. Run the native Windows
Terminal rows on Windows. Run the formative participant protocol only after
recruiting participants and obtaining the consent described in
[terminal-ui-usability-study.md](terminal-ui-usability-study.md). Keep these
Windows and participant items NOT RUN until their evidence is recorded; automated formatter and
PTY results do not satisfy them.

## Execution record: 2026-11-20

The available host was macOS 27.2.1 (build 26B131), ARM64. Kernel PTY execution
was available. Native Terminal application inspection was attempted but macOS
denied Apple events with error -1743. No native Windows runtime or usable
screen-reader automation session was available. The native observation matrix
above therefore remains NOT RUN; the following results are automated evidence.

| Executed check | Result |
| --- | --- |
| macOS PTY lifecycle suite | PASS: 7 tests, including resizing, failure cleanup, interruption, and static-mode controls. |
| Formatter suite before capture correction | PASS: 209 tests; capture inspection nevertheless exposed a narrow-header defect. |
| Corrected header regression | PASS: 1,144 combinations of 11 grades, 13 widths, 4 themes, and styled/plain branches; boxed rows must have equal widths and retain the grade. |
| Final full test suite after correction | PASS: 975 library tests, integration suites including all 7 PTY tests, and 79 doc tests; existing ignored tests remain ignored. The verification summary records a discrepant count of 976 for the same date. |
| Final strict Clippy, release build, locked Rust 1.86 check | PASS. |
| Fixture transcript captures | PASS: 40x24, 60x24, 80x24, 120x24, 80x4, and 40x8; each exited 0 and retained exactly one final report. |

The first capture inspection showed `A+ · 100` wrapping the 40-column boxed
header. The renderer now reserves the actual grade width before truncating its
label and uses the same label allocation for styled and plain output. The final
captures were inspected again; the header remained on three aligned rows at every
captured size. Below 24 columns it uses a single truncated line rather than a box.

Actual corrected 40-column PTY output (`NO_COLOR=1`):

```text
  ┌───────────────────────────────────┐
  │  ◉ NETSPEED  ·  Excep…  A+ · 100  │
  └───────────────────────────────────┘
```

Local evidence is saved at
`/private/tmp/netspeed-native-acceptance-20261120T125525Z/`: raw `.ansi` streams,
plain transcripts, test/build logs, `results.json`, per-file source hashes,
`candidate.patch`, and `candidate-source.tar.gz` (including untracked source).
The fixture executable is also identified by its SHA-256 in the results. This
temporary directory is local evidence, not a committed or published artifact;
preserve it separately if needed for later acceptance. Captured throughput values
come from local HTTP fixtures and do not describe internet performance. These
transcripts establish text rendering evidence, not screenshots or contrast review.

### GUI access follow-up

A subsequent unsandboxed read-only Terminal version query succeeded (2.15), so
the original -1743 denial was not consistently reproducible. A request for window
count and visual profiles timed out with -1712. A separate read-only automation
permission preflight also stalled and was terminated. This does not establish
that automation permission is granted or that GUI inspection is available.

The task process and Terminal process belonged to UID 501, while the active
desktop belonged to UID 503. Resume GUI checks from the intended UID 501 desktop
before changing privacy settings. If macOS requests consent there, approve only
Terminal control for the requesting application. Existing consent can be reviewed
in **System Settings > Privacy & Security > Automation**, following
[Apple's instructions](https://support.apple.com/en-ie/guide/mac-help/mchl07817563/27/mac/27).
Do not assume the requesting application label; use the one actually shown by
macOS. No privacy database was edited and no global permission reset was performed.

Use a bounded read-only probe to confirm that actual application state is
accessible before opening test windows:

```sh
osascript -e 'with timeout of 10 seconds' \
  -e 'tell application "Terminal" to get {version, count of windows}' \
  -e 'end timeout'
```

A successful version-only query is insufficient. Window access and actual native
captures must succeed before any GUI acceptance row is marked PASS.

### Follow-up verification: 2026-11-21

After the terminal metadata and bounded-history refinements, `cargo test --locked`
passed with 979 library tests, all integration suites (including 7 PTY tests),
and 79 doc tests. The latest run also covers C1 and ESC-prefixed CSI/OSC/DCS/SOS/
PM/APC terminal sequences. The first sandboxed attempt could not bind local mock sockets;
the PTY suite and full suite passed when rerun with loopback access. Strict Clippy,
format checking, optimized build, Rust 1.86 production check, and offline package
verification also passed. `cargo deny --locked check` passed advisories, bans,
licenses, and sources with existing duplicate-dependency warnings.

The repository `just qa` recipe's tests, strict lint, docs, local fixture suites,
and Python checks passed. Its packaging step rejects a dirty checkout by design;
`cargo package --locked --offline --allow-dirty` then verified the 135-file
package, and an isolated `cargo install --path . --locked --offline` smoke test
reported version 0.10.4 and rendered help successfully. Crates.io registry parity
remains unverified.

The ignored optimized renderer-evidence test measured frame construction and
hidden/live/contended publication without terminal I/O. These measurements are
recorded in [terminal UI verification](terminal-ui-verification.md); they do not
replace native terminal observation. macOS GUI capture, screen-reader use, native
Windows Terminal interaction, and profile-specific participant sessions remain
NOT RUN.

The explicitly ignored local fixture groups also passed with loopback access: 5 socket regressions, 2 mock-network tests, 5 upload/fetch tests, and 3 e2e tests.

### Live invocation observation: 2026-11-21

The current release binary was rebuilt from the latest checkout and run in the
available macOS PTY. The default invocation displayed server discovery, selected
server context, latency, changing download rates, collected samples, transferred
bytes, and the upload phase. The selected server's upload endpoint then failed
with a network error; the CLI exited 69 and did not present a successful final
report. This does not establish why upload failed or whether rendering affects
measurement values.

A second invocation with `--no-upload` completed the download and displayed the
persistent final report, with upload explicitly marked skipped. The report
included connection diagnostics and profile interpretation. The terminal
dimensions and process exit status were not captured. The normal client-IP field
was present in the report; its value is intentionally omitted from this record.

`--no-download --no-upload --no-live-ui` then completed with exit status 0. It
displayed a static report with both transfer phases clearly marked skipped and
the selected server context. The normal client-IP field was present in the
report; its value is intentionally omitted from this record. Terminal
dimensions were not captured. No screenshot, window resize, or screen-reader
observation was included in the submitted Warp run.

The user also ran the monochrome reduced-motion command in Warp with VoiceOver
enabled, `NO_COLOR=1`, `PREFER_REDUCED_MOTION=1`, `--theme monochrome`, and
`--no-emoji --no-download --no-upload`. The transcript showed static output,
both transfer phases marked skipped, server context, and the final report. Warp
version and terminal dimensions were not reported. The spoken reading order and
whether VoiceOver clearly announced skipped phases were not reported, so this
does not yet count as screen-reader acceptance.

When asked whether VoiceOver read the report in a useful order and clearly
announced the skipped phases, the user answered no. Record the screen-reader
acceptance criterion as FAIL; the exact missing or confusing announcements are
not yet described, so do not infer a specific cause.

The user then ran `cargo build --release --locked &&
./target/release/netspeed-cli --no-upload` in Warp on macOS and provided the
resulting transcript. The release build completed, and the final
report showed the measured download and diagnostics, upload marked skipped,
server context, and a profile interpretation. The client address was masked in
the shared transcript. This confirms one native final-report presentation; the
terminal dimensions, resize behavior, and live frames were not included.

The bounded GUI access probe was retried on 2026-11-21. `osascript` failed with
`Can’t get application "Terminal"` (-1728) after an Apple Events service
connection error, and `open -Ra Terminal` reported that the application could
not be found. No GUI window was opened, no privacy setting was changed, and no
screenshot or accessibility observation was possible in this environment.
