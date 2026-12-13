# Terminal UI scorecard

This scorecard separates source and automated evidence from native-terminal and
participant evidence. Scores are preliminary self-assessments of the checked-out
implementation and recorded checks, not independent product ratings. Use a 1–10
scale: 9 means the listed acceptance criteria pass with no known major gap; 10
requires sustained, independent evidence across supported environments. Do not
assign a number when the required evidence has not been collected.

## Current assessment

| Category | Current assessment | Evidence needed to reach or confirm 9+ |
| --- | ---: | --- |
| Measurement integrity | 9.5 | Keep deterministic enabled/disabled replay equivalent for samples, peaks, and byte totals. |
| Core functionality | 9.0 | Keep complete, skipped, failed, interrupted, and unavailable states covered by deterministic tests. |
| Live and final UX | 8.5 | One macOS Warp final report is now observed; capture Warp version, terminal dimensions, live frames, and resize behavior to complete native visual review. |
| Responsive layouts | 9.0 | Retain width/height buffer coverage and pass native resize observation. |
| Rendering performance | 9.0 | Repeat optimized benchmarks; demonstrate bounded publication and no measurement-result drift. |
| Reliability and cleanup | 9.0 | Pass PTY interruption/failure cases and native terminal cleanup on each supported OS. |
| Machine-readable output | 9.5 | Preserve exact JSON, JSONL, and CSV contract tests and stdout cleanliness. |
| Compatibility | 8.5 | Rust 1.86 and Unix checks pass; collect native Windows Terminal lifecycle evidence. |
| Terminal text safety | 9.0 | Keep control/ANSI/bidi sanitization tests and cover hostile metadata fixtures. |
| Interpretation accuracy | 9.0 | Existing deterministic tests cover all profiles and partial/degraded evidence; keep these tests coupled to measurement semantics. |
| Maintainability | 9.0 | Preserve measurement/presentation separation and avoid unrelated abstraction growth. |
| Automated verification | 9.5 | Keep full test, lint, package, MSRV, security, and multi-platform CI gates green. |
| Documentation | 9.0 | Keep usage, limitations, acceptance steps, and release guidance aligned with actual behavior. |
| VoiceOver compatibility | DEFERRED / NOT SCORED | VoiceOver acceptance is paused by scope decision; the project makes no VoiceOver support claim. |
| Participant usability | NOT SCORED | Complete the protocol in [terminal UI usability study](terminal-ui-usability-study.md). |
| Installation and release channels | NOT REASSESSED | GitHub latest release is v0.11.0; this checkout's Cargo manifest says 0.10.4. Homebrew and crates.io parity were not verified in this review, so do not infer that this dirty checkout matches the published artifacts. |

The numeric values are review estimates, not measured user outcomes. A score
below 9 is a work item only when a concrete failure or acceptance gap is found.
For unscored categories, record PASS, FAIL, or NOT RUN evidence before assigning
a score. Re-score each category independently; do not use an aggregate average
to conceal a weak or unverified area.

Distribution evidence refreshed 2026-12-13: [GitHub latest release](https://github.com/mapleDevJS/netspeed-cli/releases/latest)
identifies v0.11.0. The current checkout's Cargo manifest remains at 0.10.4.
The Homebrew formula and crates.io version were not independently verified by
the available review tools; verify all channels and the candidate manifest
before a release or installation-parity claim.

## Review cadence

Update this table after a meaningful implementation change or acceptance run.
Record the candidate commit and dirty-worktree patch, environment, test command,
result, and evidence location in the linked verification and native-acceptance
records. Leave unavailable platforms and unrun studies unscored.
