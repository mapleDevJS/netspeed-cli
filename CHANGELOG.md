# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `--interactive` opens a full-screen session to run a test, watch it live, cancel it, and
  rerun it, without re-invoking the command each time: `R` runs, `Esc` cancels or closes
  help, `?` toggles help, and `Q` or Ctrl+C quits (cancelling a running test first). It
  reuses the one-shot run's live progress and card report, always shows the card report
  regardless of `--format` or a config-file `format` (a config-file value is ignored, not
  refused), saves finished runs to history unless disabled, and refuses to start — with a
  configuration error — without a terminal on both input and output, below 80x24 columns
  (an already-running test keeps going while you resize back above it), or together with
  `--quiet`, `--list`, `--history`, `--share`, or a command-line machine-readable format.
  The terminal is restored on quit, error, panic and termination signals. One-shot runs are
  unaffected and never use the alternate screen (#325).
- During a run, the live display now shows the same latency, download and upload cards as the final
  report, a chart of the current transfer, a thin progress bar, and elapsed and transferred data;
  finished cards stay visible while later phases run. The progress bar and its "of Ns" total appear
  only when the phase has a real target (a fixed `--duration`, or the default byte cap); with
  `--unlimited-bytes` neither is shown, since there is nothing to measure them against. Narrower or
  shorter terminals show the same information as plain lines instead of boxes, and never a partially
  drawn card. `--no-live-ui`, `--quiet`, `--minimal`, machine-readable output, `NO_COLOR`,
  `PREFER_REDUCED_MOTION`, `CI`, and `TERM=dumb` are unaffected (#322).
- The default report compares the run with the average of your recent runs, separately for download
  and upload, once the local history holds at least two earlier runs (#320).
- For contributors: `bench_server` can limit the rate of each connection (`--rate`), go silent
  (`--silent-after`) or reset the connection (`--reset-after`) after a given amount of test data, on all
  connections or on every Nth (`--every`). Without options it answers as before (#427).
- For contributors: `Orchestrator` now separates a run from its display through
  `presentation.rs`. A discovery warning, a degraded phase, a failed history save, and
  sharing's progress lines all go through `Orchestrator::presentation()` instead of printing
  directly, so a run with no display (`Orchestrator::run_captured`, exercised by tests, not
  yet wired into the CLI) returns its result, warnings and errors without printing, while
  still saving history. One-shot output, exit codes and history are unchanged (#324).
- For contributors: `tests.yml` now also runs the regular tests, socket tests and release build on Linux
  arm64 (`ubuntu-24.04-arm`) for every pull request (#381).
- For contributors: `tests.yml` now runs the regular tests on Windows for every push to `develop`, and
  a failing test does not stop the other test binaries. Pull requests do not wait for it. In `ci.yml`, a failure on one
  platform no longer cancels the others (#367).

### Changed

- Human-readable reports that showed the "is rated …" interpretation now say what the result means in
  plain words, for example "Fast and steady. Latency rises during uploads, so calls may lag while
  files upload." Fixed rules choose the words from the measured values and the profile; see
  [the methodology](docs/METHODOLOGY.md#plain-sentence-summary). Machine-readable output is unchanged
  (#321).
- Plain `netspeed-cli` now prints a card report: latency, download and upload cards with a grade each,
  the overall grade and profile, then latency under load, throughput over time and data used. This is
  the restyled `dashboard` format. `--format detailed` prints the previous default report, which also
  shows the client IP address, throughput variation, bufferbloat grades and the completion time.
  `--minimal` and machine-readable output are unchanged (#320).
- **Breaking for Rust code that uses unsupported modules:** `history::get_averages` and
  `history::format_comparison` are removed. See
  [the migration guide](docs/config-migration.md#v0190--unreleased) (#320).
- **Breaking:** with no profile set, grades now use `casual` (relaxed thresholds for everyday use)
  instead of `power-user`, in every output format and in the library API. An unknown `--profile` value
  still falls back to the new default, and the warning names it; an unknown `profile` in the config
  file is still a validation error, unchanged. `--profile power-user` and `profile = "power-user"`
  give the same grades as before. JSON, JSONL and CSV keep the same fields;
  only the default grades change. See
  [the migration guide](docs/config-migration.md#v0190--unreleased) (#323).
- For contributors: a push no longer repeats the pre-push gate when `just ci-local` has passed on the
  same clean commit in that worktree, with the same tools and benchmark reference.
  `NETSPEED_FULL_GATE=1` still runs the full gate. Run `just install-hooks` to update the pre-push hook
  (#425).
- **Breaking for Rust code that uses unsupported modules:** `download::DownloadConfig` and
  `transport::TransferConfig` have a new field, `stall_timeout`, which replaces the client's total timeout
  for HTTP downloads. `api` is unchanged. See
  [the migration guide](docs/config-migration.md#v0190--unreleased) (#399).
- For contributors: `just qa`, `just qa-full` and `just ci-local` now stop before their first stage when
  the volume with the Cargo target directory has too little free space, instead of failing minutes later.
  `NETSPEED_MIN_FREE_GIB` overrides the threshold (#347).
- For contributors: `just ci-local` no longer needs Docker or `act`. The Ubuntu checks that only its
  Docker jobs ran before a merge (socket tests, release build, documentation, packaging, publication dry
  run, workflow lint, all script tests, `cargo deny` and the minimum Rust version) now run in the hosted
  `tests.yml` on every pull request, so a Linux-only failure appears after a push. `just act-test` and
  `just act-quality` remain for debugging workflows. Run `just install-hooks` to update the pre-push hook (#186).
- For contributors: the gate now runs ShellCheck on every script in `scripts/` and `benchmarks/`. A new
  test fails when the gate runs a shell script whose changes would not get the full gate, unless the
  script is a named exception (#378).

### Fixed

- With `--protocol raw`, a connection that breaks or that the server closes during the test is now
  reported as a failed stream, as over HTTP: a warning with the cause, `N of M streams failed` in
  `phases.download.reason` or `phases.upload.reason`, and exit code 69 when every stream fails. Before,
  the shortened test looked like a normal result. A raw upload whose first data the server never confirms
  now also exits with 69 instead of 65 (#356).
- **Methodology 2.1.0:** a download or upload with a failed stream now has `low` confidence, over HTTP
  too. It could be `high` before. How speeds and grades are calculated is unchanged, so results stay
  comparable with 2.0.0 (#356).
- A long HTTP download test, such as `--duration 20s`, no longer fails on a slow link while data is still
  arriving. `--timeout` (default 10 seconds) limited the whole download of each test file; in the download
  test it now limits only how long the server may send nothing. A download that stalls that long still
  fails, and the error now says that the server sent no data (#399).
- A config file that is there but cannot be read now stops the run with exit code 65, strict or not,
  because it may contain TLS settings. Before, a normal run continued without them. A broken symbolic
  link or a config folder without access gave no message, even in strict mode. **If a run now stops,
  fix the access or remove the file; `--show-config-path` prints where it is.** On macOS and
  Linux this can include running as a user who cannot open the home folder in `HOME`: set `HOME` to one
  they can open. A missing file is still not a problem (#363).
- For contributors: a new branch cut from `main` now gets the gate and the benchmark reference that fit
  its own changes. Both used the merge-base with `origin/develop`, so the whole last release counted as
  changed until `main` was merged back (#359).

## [0.19.0] - 2026-12-29

### Added

- Errors now report their underlying cause. JSON and JSONL errors gain an optional `causes` list,
  and human output prints `Caused by:` lines. A failure such as "error sending request" can now be
  told apart as a connection reset, a refused connection or a timeout. Per-stream
  `Warning: … stream N failed` lines append the same causes (#274). A server or Probe that cannot be
  reached at all is still reported without the cause (#357).

### Changed

- **Breaking for Rust code that uses unsupported modules:** several `cli::Args` fields
  are now `Option` (#299), and `config::resolve` is the only function that builds a configuration
  from flags and a file. `config::ConfigSource` and its sub-types, the older `config` functions that
  loaded, merged or validated settings, and `Orchestrator::new` are removed (#307). `api` is
  unchanged. See [the migration guide](docs/config-migration.md#v018x--v0190).
- **Breaking for Rust code that uses unsupported modules:** the report code that no command ever
  showed is removed: latency percentiles, estimated download times, usage targets, the verbose
  stability section, and the `UserProfile::show_*` methods. The output of every format is unchanged.
  See [the migration guide](docs/config-migration.md#v018x--v0190) (#310).
- **Breaking for Rust code that uses unsupported modules:** `print_error`, `print_machine_error`,
  `render_machine_error` and `suggestion_for_error` in `bin_errors` take a new `probe_mode` argument.
  See [the migration guide](docs/config-migration.md#v018x--v0190) (#270).
- An invalid config value no longer discards the whole file: only that key is ignored. Strict mode
  now fails on every invalid value, except that an unusable URL in `share_endpoint` fails only with
  `--share`. An invalid `tls_version` or `pin_certs` always stops the run, and so does a file that
  cannot be parsed if it mentions either key outside a comment line. A file that cannot be read does
  not: the run continues without its settings, TLS ones included (#363). Unknown and deprecated keys
  print a warning (#299).
- For contributors: the Git hooks now run in every linked worktree. Run `just install-hooks` once to
  upgrade; until then `just hooks-status` reports the old setup. The gate's test and socket stages
  use an empty home folder and fail if a test saves history there, and `NETSPEED_FULL_GATE=1 git push`
  works again (#311).
- For contributors: the gate's packaging checks now build in `target/package-check`, so `cargo build`
  no longer keeps an old binary after `just qa`. Run `cargo clean -p netspeed-cli -p netspeed-probe`
  once in existing checkouts. Clippy now rejects prints in the config and HTTP client code (#315).
- For contributors: the gate's benchmark comparison now measures a branch against its merge-base with
  `origin/develop` instead of `main`, and edits only to `package.include` or `package.exclude` skip it.
  `NETSPEED_BENCH_REF=<ref>` chooses another reference; release runs set it to `main` (#345).
- For contributors: the gate's README check now fails when packaged Rust code embeds a file that the
  published crate does not contain (#346).
- The published crate no longer contains repository scripts, benchmark data, CI files or contributor
  docs, which cuts the download from 491 KB (0.18.0) to about 313 KB. The installed program is
  unchanged (#230).

### Fixed

- The config file keys `protocol`, `format`, `quiet` and `no_emoji` were documented but ignored;
  they now apply. **Check your config file for values you had forgotten.** `--no-emoji=false`
  overrides `no_emoji` (#299).
- An explicit flag now beats the same setting in the config file even when it equals the default, as
  `--timeout 10`, `--theme dark` and `--csv-delimiter ,` do. Different settings can still interact:
  `duration` in the file wins over `--unlimited-bytes`, and `--minimal` changes the
  report only in the `detailed` format (#299).
- Failures use the JSON error format when the config file selects `json` or `jsonl` (#299).
- `api::run_speed_test` no longer reads the user's config file or prints warnings about it (#299).
- `--probe-url` runs now print Probe-specific tips (also in the `suggestion` field of JSON errors)
  when a transfer fails or the Probe cannot be reached, instead of advice about proxies,
  `--single`, `--no-upload` or `--server` that does not apply to a Probe (#270).
- JSON and JSONL results contain `ping_ci_95` once instead of twice. The value is unchanged (#308).
- Transfer warnings now appear in every kind of CLI run. A failed HTTP stream reports its cause on stderr
  when there is no live display, such as in CI, with `--quiet` or with JSON output; it used to be lost.
  The `--protocol auto` warning about falling back to HTTP no longer breaks into the live display, and
  `api::run_speed_test` no longer prints it. Long transfer warnings keep their causes instead of being
  cut at 240 characters (#309). With `--protocol raw`, a stream that breaks after its first data still
  ends early without a warning (#356).

### Documentation

- The README, `--help` and the manual page no longer describe report features that do not exist:
  P50/P95/P99 latency, estimated download times and a comparison with your historical average. They
  now say that a profile changes grades and wording, not which sections are shown (#310).

## [0.18.0] - 2026-12-18

### Changed

- `--probe-url` results now label their grades as a path rating in human output: the dashboard
  header reads "PATH RATING", the rating line reads "Path rating:", and the interpretation starts
  with "Path to this Probe:". JSON output is unchanged (#224).

### Added

- Probe: opt-in per-source-IP limits `--max-connections-per-client`, `--max-bytes-per-client` and
  `--max-requests-per-second`. Each answers `429` when exceeded; defaults are off, so existing
  behavior is unchanged. Authentication and TLS remain out of scope (#255).
- Probe README: deployment topologies (trusted private network supported; reverse proxy and TLS
  unverified and unsupported by the client) and what the limits do and do not protect against (#248).
- `scripts/probe-lan-rehearsal.sh`, a client-side rehearsal for `--probe-url` against a Probe on
  another machine on a trusted private network, with an optional macOS packet capture limited to
  the client's own packets (#147 Stage 2). Documented in the Probe README.
- `scripts/transport_rtt_comparison.py` and `docs/transport-rtt-comparison.md`: a matched raw TCP vs
  HTTP comparison procedure for long-RTT downloads. It prints a plan unless a live run is explicitly
  authorized and does not change client behavior (#114, investigation).

## [0.17.0] - 2026-12-18

### Added

- `netspeed-probe`, a separate MIT-licensed workspace package: a bounded HTTP measurement
  endpoint (default limits: 8 connections, 32 MiB per request, 2 GiB total per process,
  60 s per request; loopback bind by default), and `--probe-url`, an explicit client mode that
  measures latency, download and upload against it. No speedtest.net request, no fallback, no
  redirects and no proxy in this mode; JSON gains a `probe` object only for Probe runs. Stage 1
  is verified on one machine over loopback only (#147); the default Speedtest.net mode is
  unchanged.

### Changed

- The pre-push hook runs the native fast gate (`just qa`, no coverage, publish dry run, benchmark
  or Docker) for code, config and README changes instead of the full `just ci-local`. Changes to
  the gate itself (`ci.yml`, `tests.yml`, `ci-checks.sh`, the hook scripts, the `Justfile`,
  `deny.toml`, `rust-toolchain.toml`) and anything unclassifiable still run the full gate, and
  `NETSPEED_FULL_GATE=1` forces it. `just ci-local` remains required on the candidate commit before
  a PR merges (`docs/review-policy.md`). Run `just install-hooks` to pick up the new hook (#188).

### Fixed

- The pre-push hook prints its selected scope and the reason (empty, docs, tooling, forced full,
  missing or failing classifier, README or mixed changes) before running any check, and warns when
  the installed copy differs from the checkout's `scripts/pre-push.sh`. `just hooks-status` detects
  an older installed hook without changing anything, and `just install-hooks` is now idempotent,
  upgrades only known older copies, and refuses to overwrite a custom hook or hooks path (#194).

### Documentation

- `docs/METHODOLOGY.md` says methodology 2.0.0 was introduced in crate 0.16.0. The copy at the
  `v0.16.0` tag, which `--methodology` links to, still reads "not yet in a release" and lists 2.0.0
  as "unreleased"; that wording is wrong for 0.16.0, and the tag is not changed.
- `ROADMAP.md` matches the issue tracker: done items (#164, #173) and items closed as not planned
  (#178, #180, #182) have their own sections. `docs/openssf-best-practices.md` no longer calls
  `test_continuous_integration` both Met and Unmet: `tests.yml` meets it. The fuzz-harness gap
  links its issue (#209).

## [0.16.0] - 2026-12-17

### Documentation

- Use release-tag links for `--methodology`, correct the 0.15.0 methodology
  reference, and verify the documented methodology version in the release test
  suite. Document pre-1.0 compatibility without changing measurement behavior.
- README: state that the MIT License covers the software and does not grant permission to use
  Speedtest.net or third-party test servers, and link the Speedtest Terms of Use next to the
  network disclosure. The README no longer says that using the CLI needs no agreement beyond MIT.
- Document the review policy for a solo maintainer, static-analysis coverage, and an OpenSSF
  Best Practices assessment (`docs/review-policy.md`, `docs/static-analysis.md`,
  `docs/openssf-best-practices.md`). `SECURITY.md` no longer lists a stale supported version.
- The project holds the OpenSSF Best Practices Passing badge (project 18288); the README shows it
  and `docs/openssf-best-practices.md` records the evidence. The fuzz harness is documented as not
  functional instead of claiming runnable targets.
- README: add a "Windows testers wanted" callout (a fresh install and one run in Windows Terminal,
  reported in Discussion #200; it does not replace the native acceptance in #153) and a one-time
  Ko-fi support badge in place of the footer link; add the Ko-fi page to `.github/FUNDING.yml`.
  The CLI, licence and release process are unchanged.
- Record the OpenSSF Scorecard result after the Passing badge (aggregate 7.9 to 8.1,
  `CII-Best-Practices` 0 to 5) in `docs/static-analysis.md`, and note that its `Fuzzing` score does
  not mean the fuzz harness runs.
- Add `ROADMAP.md` (next 12 months and non-goals), SPDX and copyright headers on every Rust file
  with a script-test check (`scripts/check_spdx_headers.py`), and a build-hardening section in
  `docs/security-audit.md`. `unsafe_code` is now denied crate-wide; the existing terminal, start-up
  and test `unsafe` blocks opt in explicitly.

### Changed

- **Methodology 2.0.0: `sustained` is now the median of the trimmed band** (bottom 30 % and top
  10 % removed), not its 90th percentile ([#135](https://github.com/mapleDevJS/netspeed-cli/issues/135)).
  On a bursty series the P90 landed in the upper tail: replaying the published real-server data
  gave sustained at 1.73 times the average for raw upload and 1.38 for download (median of runs),
  against 1.19 and 1.23 with the median, and loopback at most 1.17 instead of 1.50. The average,
  median, untrimmed P90, peak, confidence, grades and all field names are unchanged. Results
  carry `methodology_version` `2.0.0`; **`sustained` is not comparable with 1.x results**. Results
  saved without the field still load as `1.0.0` and are no longer relabelled with the current
  version. The dashboard labels read "sustained median of P30-P90 band", and the bursty-upload
  note now fires on about 16 % of real-server raw uploads instead of most of them. The replay is
  of old samples, not a new measurement; see `docs/METHODOLOGY.md`.
  **Migration:** anything that reads `sustained_bps`, `download_sustained_bps` or
  `upload_sustained_bps` sees lower values, about 30 % lower for a typical real-server raw upload
  and about 10 % lower for download, and `methodology_version` is `2.0.0`. To compare with a run
  from 0.15.0 or earlier, use `download` / `upload` (the phase average), `*_median_bps`,
  `*_p90_bps` or the peak, which are unchanged, or re-run both on this version. Do not mix 1.x and
  2.x `sustained` values in one series.
- A light `tests.yml` workflow runs `cargo test` on Ubuntu for pushes and pull requests to `develop`
  and `main`, so every commit on a shared branch has an automatic test run. All other non-release
  workflows stay manual-only, and the full gate is still the local `just ci-local`.
- Issue forms use `fix:` / `feat:` title prefixes, a Task form is added (Why, To do, Acceptance
  criteria, Out of scope), and blank issues are off. `CONTRIBUTING.md` documents the title
  convention, labels and milestones, and `scripts/close_shipped_issues.py` closes the issues a
  release shipped.
- The pre-push hook runs a light `just docs-check` for pushes that change only documentation
  files, instead of the full `just ci-local` gate. `NETSPEED_FULL_GATE=1` forces the full gate.
- The pre-push hook skips the gate for a push with no tree change, such as a sync merge,
  and the full gate skips the benchmark comparison unless `src/`, `benches/` or build
  configuration differ from `main`. A tree compared with itself can only fail on noise.
  `NETSPEED_FULL_GATE=1` and `NETSPEED_FORCE_BENCH=1` force the full gate and the benchmark.
- `just ci-local` and `scripts/ci-checks.sh` print a per-stage timing table. The pre-push hook
  runs a lighter `just tooling-check` for pushes that change only documentation plus release and
  security tooling. Changing the benchmark comparison scripts no longer triggers a benchmark run.
- The manual `Security Scorecard` workflow now writes JSON instead of SARIF, prints per-check
  scores in the job summary, and enforces a real minimum score (`min_score` input, default 7).
  The old threshold step read a score the SARIF never contained and could not fail. Scorecard
  results are no longer uploaded to code scanning.

## [0.15.0] - 2026-12-17

### Changed

- `--format dashboard` headlines the sustained speed, like the default format, and falls
  back to the average when a phase has no sustained value. Display only: no metric, JSON
  field, grade or confidence changes.

- The dashboard prints a note, with the average, when a raw TCP upload's sustained value is
  at least 1.3 times its average (across four real servers it read 1.2 to 2.8 times, and
  download read 1.06 to 1.64 times). Display only: no metric, JSON field, grade or
  confidence changes.

- Raw TCP uploads send 4 MiB per `UPLOAD` command after a 512 KiB first command (was
  512 KiB throughout), so a fast link is not left idle waiting for each `OK`. On a
  loopback benchmark against the bundled `bench_server`, single-stream raw upload rose
  from 47,798.3 to 83,210.4 Mbit/s (43.4 % to 75.6 % of `iperf3`). The result is in
  [`benchmarks/RESULTS.md`](benchmarks/RESULTS.md). Against one speedtest.net server the
  average raw upload rose from 449.7 to 1,038.6 Mbit/s (default streams) and from 130.8
  to 700.0 Mbit/s (`--single`); there, the `sustained` upload figure reads 1.6 to 1.85
  times the average (1.2 to 2.8 times across four servers), so quote the average.
  Raw download changes separately (next entry); the HTTP transport is unchanged.

- Raw TCP downloads request 4 MiB per `DOWNLOAD` command (was 1 MiB), so each request
  round trip costs less on real paths. Unlike upload, no smaller first command is needed:
  reads are deadline-bounded and counted as they arrive. On four speedtest.net servers
  (3 repetitions each, builds interleaved), single-stream (`--single`) raw download rose 39 %
  to 78 % (for example 454 to 809 Mbit/s and 198 to 337 Mbit/s) and the default four
  streams 6 % to 21 %; on two servers the default-stream ranges overlap, so those are weak
  evidence alone. Upload and the HTTP transport are unchanged. Raw TCP results from before
  and after this change are not like-for-like. See
  [`benchmarks/RESULTS.md`](benchmarks/RESULTS.md#download-chunk-size-check).

- Raw TCP transfers open and handshake their measurement connections before the measurement
  clock and phase deadline start. Previously each stream connected inside the measured
  window, so connection setup lowered the average, could add zero-rate first samples, and on
  a slow handshake could consume the whole deadline. Raw TCP averages therefore read higher,
  most on short or high-latency runs; raw results from before and after are not like-for-like.
  No metric definition, JSON field, grade or confidence rule changes (methodology 1.0.0).
  With the handshake delayed 150 ms and 400 ms and 5 s phases, the old window lost about 4 %
  and 9 % of the average and the new one under 1 %; loopback runs cannot separate the change
  from noise, and real servers were not re-run. See
  [`benchmarks/RESULTS.md`](benchmarks/RESULTS.md#raw-tcp-connect-outside-the-measurement-window).

### Documentation

- The README no longer says server URLs come from the XML feed (discovery uses the JSON
  list) and documents `--protocol`, `--duration` and `--unlimited-bytes`.
  `docs/METHODOLOGY.md` states that the JSON `download`/`upload` fields are bit/s.
- `scripts/check_readme.py` (run by `just qa`) fails when the README's flags, value lists,
  defaults or relative links drift from `--help` and the repository, or when the README or
  description inside the built `.crate` differ from the source.
- `docs/METHODOLOGY.md`: audited against the 0.14.1 source. Corrects the even-count median
  (the upper middle sample), sampling intervals, the measurement clock (raw TCP connect is
  inside the window), HTTP upload payload sizing, how the termination reason is inferred and
  field units. Adds a worked example, reported-field and comparability sections, and marks
  changes made after 0.14.1. No measurement behavior or methodology version change.
- Published the first benchmark results: a loopback comparison against `iperf3` with
  raw data, environment and an explicit list of where netspeed-cli underperforms. See
  [`benchmarks/RESULTS.md`](benchmarks/RESULTS.md). The first run compared different
  stream counts and was corrected with single-stream and 4-stream like-for-like runs.
- Published a four-server before/after check of the raw-upload change, with redacted raw
  data for each server. Sustained read 1.25 to 1.64 times the average for download on
  three of the four servers, so the earlier "about 1.1" (one server) is corrected. See
  [`benchmarks/RESULTS.md`](benchmarks/RESULTS.md#four-server-check).
- Published a real-server before/after check of the raw-upload change, with redacted raw
  data and a documented caveat about `sustained` on bursty upload. See
  [`benchmarks/RESULTS.md`](benchmarks/RESULTS.md#real-server-check-before-and-after-the-raw-upload-change).
- Published a four-server before/after check of the raw download command size (1 MiB vs
  4 MiB), with redacted raw data. See
  [`benchmarks/RESULTS.md`](benchmarks/RESULTS.md#download-chunk-size-check).
- `benchmarks/run.sh` writes a `run.log` (commands, UTC times, exit codes), interleaves
  the tools, and gains `NS_SINGLE` and `IPERF_STREAMS` for equal stream counts.

## [0.14.1] - 2026-12-15

### Fixed

- Client location lookup now uses `speedtest-config.php`; the iOS config endpoint no
  longer returns coordinates, which caused a "could not determine client location"
  warning on every run and disabled distance-based server ranking.
- Server list now comes from the `api/js/servers` JSON API (nearest 85). The legacy
  `speedtest-servers-static.php` feed returns only 10 Brazil servers, so the CLI
  ranked and tested servers thousands of kilometres away.

## [0.14.0] - 2026-12-15

- Adopt a Contributor License Agreement (`CLA.md`) for **future** contributions,
  collected by the CLA Assistant bot on pull requests. The CLI remains
  **MIT-licensed and free**, and every existing release remains MIT forever; the
  `LICENSE` file is unchanged. Contributors keep their copyright and grant the
  maintainer a license that includes sublicensing and relicensing. The aim is to
  keep the project able to sustain itself through a future hosted or commercial
  tier without restricting end users. Using netspeed-cli requires signing
  nothing.
- Add `docs/METHODOLOGY.md`, a versioned statement of how each metric is
  measured (latency, jitter, packet loss, transfers, sustained throughput,
  bufferbloat), how grades are computed, the known limitations, and where the
  approach differs from Ookla's. The current methodology version is `1.0.0`; it
  describes the behavior of 0.13.0 and no metric definition changed.
- Add `methodology_version` to every JSON, JSONL and CSV result, to saved history
  (older entries read as `1.0.0`), and to the footer of the human-readable
  report. `netspeed-cli --methodology` prints the version and where to read it.
  The CSV field is a new **last** column, `Methodology Version`; parsers that
  read columns by position keep working if they ignore trailing columns.
- Methodology version policy: `methodology_version` follows semantic versioning
  and is independent of the crate version. A breaking change to a metric
  definition bumps the **major** version, a new metric or field bumps the minor
  version, and a wording fix bumps the patch version. Every methodology change is
  recorded in this changelog and in the document's version history.
- Add opt-in `--share[=auto|local|url]`, `--share-endpoint`, `--share-out`,
  `--share-anonymize` and `--share-sign-key` (and the `share_endpoint`,
  `share_sign_key` and `share_anonymize` config keys). `--share=local` writes a
  self-contained HTML report with a SHA-256 content hash, an optional Ed25519
  signature and verification instructions; `--share=url` uploads to a result
  service you configure and prints a permalink, and fails before the test starts
  if no endpoint is configured. `--share` with no endpoint, or with an upload
  that fails, falls back to a local report with a notice. A privacy notice lists
  exactly what is shared, and `--share-anonymize` redacts IP, ISP, approximate
  location, server host and server distance before hashing. Nothing is uploaded or written without
  `--share`, and there is no default endpoint. The contract for self-hosted
  result services is in `docs/SHARE_SERVER.md`.
- Add a benchmark suite under `benchmarks/` that compares netspeed-cli with
  `iperf3` on a controlled link, with a speedtest-compatible `bench_server`
  example, a hidden `--server-url` option to measure one explicit server, raw data
  capture, and a comparison script. An optional script for the Ookla Speedtest CLI
  is labeled non-commercial research use only. No comparison run has been
  published yet; `benchmarks/RESULTS.md` says so.
- Add a "Trust signals" section to the README linking the methodology, sharing
  and benchmarks.

## [0.13.0] - 2026-12-15

- Add opt-in `--protocol raw` (alias `tcp`) to measure over the Speedtest.net
  raw TCP socket protocol on port 8080, and `--protocol auto` to try raw first
  and fall back to HTTP with a warning. HTTP remains the default. Also available
  as `protocol` in the config file and `TestOptions::protocol` for Rust callers.
- Add `--duration` to run each measurement phase for a fixed wall-clock time and
  `--unlimited-bytes` to remove the 256 MiB byte cap. Both stay bounded by a
  120 second safety timeout. Also available as `duration` and `unlimited_bytes`
  in the config file and `TestOptions`.
- Add transport, sustained, median (P50) and P90 throughput, per-phase sample
  counts and confidence, and the reason each transfer ended to JSON and JSONL
  output and to the terminal reports. Existing fields are unchanged.
- `--source` is only supported with `--protocol http`; combining it with `raw`
  or `auto` returns an error because the raw TCP transport cannot bind a source
  address.

## [0.12.0] - 2026-12-13

- Add `--no-history` and `--show-history-path` for local result history.
- Label latency and transfer phases in static reports, with the grading profile
  and reasons for skipped measurements.
- Add optional `ping_ci_95` to CLI JSON and JSONL when at least two ping
  samples are available. Completed transfers can include a `reason` when some
  streams fail. Rust callers can use `TestResult::ping_ci_95()`.
- Remove terminal control sequences and bidirectional formatting controls from
  displayed server metadata.
- Require a successful platform matrix for the commit being released and fix
  the rendered Homebrew formula permissions.

## [0.11.0] - 2026-11-20

### 🚀 Features

- Automatic inline live dashboard with responsive layouts, real throughput samples, and an explicit `--no-live-ui` override.
- Persistent final report with measured connection diagnostics and deterministic profile-aware interpretations.
- Supported Rust API for configured, result-returning speed tests.

### 🐛 Bug Fixes

- Byte-mode formatting, skipped and unavailable measurement presentation, and narrow-terminal header alignment.
- Unicode display width, terminal metadata sanitization, and renderer cleanup on interruption and failure.
- Clarified the existing TLS domain restriction option without changing its behavior.
- *(homebrew)* Update canonical tap formula path (#85)

### ⚙️ Miscellaneous Tasks

- *(release)* Update Homebrew formula for v0.10.4 (#84)

## [0.10.4] - 2026-11-19

### 🐛 Bug Fixes

- *(ci)* Release through protected main pull requests (#59)
- *(security)* Redact CA certificate paths from dry-run output (#80)

### ⚙️ Miscellaneous Tasks

- *(release)* Update Homebrew formula for v0.10.3
- *(deps)* Bump the github-actions group with 7 updates (#57)
- Enable manual checks and comparable benchmarks (#58)
- *(deps)* Bump the github-actions group with 4 updates (#62)
- *(deps)* Bump the github-actions group with 2 updates (#64)
- *(deps)* Bump github/codeql-action/upload-sarif (#67)
- *(deps)* Bump the github-actions group with 2 updates (#71)
- *(deps)* Bump Swatinem/rust-cache (#74)
- *(release)* Promote develop to main (#82)
- *(release)* Bump to v0.10.4 (#83)
## [0.10.3] - 2026-04-30

### ⚙️ Miscellaneous Tasks

- Automate release channel sync
- Harden release workflows
- Use release token for publishing
- Render formula after release tag exists
- Allow release generated docs bump
- Allow dirty package dry run during release prep
- Use release token for release pushes
- *(release)* Bump to v0.10.3
## [0.10.2] - 2026-04-30

### 📚 Documentation

- Update crates.io readme packaging

### ⚙️ Miscellaneous Tasks

- Disable scorecard result publishing
- Fix release formula version update
- Disable scorecard result publishing
- *(release)* Bump to v0.10.2
## [0.10.1] - 2026-04-30

### 🐛 Bug Fixes

- *(docs)* Remove broken intra-doc link to pub(crate) ConfigSource::from_args
- Harden release readiness gates

### 📚 Documentation

- Update crate documentation for v0.10.0
- Fully update README to match current codebase
- Fully update README to match current codebase

### 🚜 Refactor

- Engineering audit — correctness fixes, God Module split, test coverage

### ⚙️ Miscellaneous Tasks

- Improve release readiness gates
- Fix scorecard action inputs
- *(release)* Bump to v0.10.1
- Fix release changelog generation
- Fix release formula version update

### 💼 Other

- Update Homebrew formula to v0.10.0
- Update lockfile and man page for v0.10.0
## [0.10.0] - 2026-04-28

### 🚀 Features

- *(ui)* Enhance progress bar with sparkline, trend, adaptive width and implement dashboard format

### 🐛 Bug Fixes

- Restore full speed test workflow with animated progress bar
- *(ci)* Remove invalid escaped quotes from stale and lockfile workflows
- *(ci)* Remove invalid escaped quotes from auto-merge, release, and security-audit workflows
- *(ci)* Add explicit permissions to all workflow jobs (CodeQL CWE-275)

### 📚 Documentation

- Update AGENTS.md with lint/qa/hooks commands

### 🚜 Refactor

- Improve architecture to 10/10 SOLID compliance
- *(ui)* Replace direct owo_colors calls with Theme/Colors abstraction

### ⚙️ Miscellaneous Tasks

- Sync local QA gate with CI and add pre-push hook

### 💼 Other

- Update Homebrew formula to v0.9.0
- Bump to v0.10.0
## [0.9.0] - 2026-04-27

### 🚀 Features

- *(tls)* Add TLS configuration options
- *(tls)* Add TLS configuration options
- *(tls)* Add TLS configuration options
- *(automation)* Add changelog generation, commitlint, and benchmark tracking
- *(security)* Add detect-secrets, security hooks, and audit tooling
- *(ci)* Add automation workflows for deps and changelog
- Add machine-readable error output and config refactoring

### 🐛 Bug Fixes

- Address audit findings - clippy lint, formatting, security policy, coverage threshold
- Address formatting and add RUSTSEC-2026-0104 advisory ignore
- Regenerate Cargo.lock clean
- Ignore RUSTSEC-2025-0134 for unmaintained rustls-pemfile
- *(ci)* Resolve action resolution and Windows path issues
- *(tests)* Use temp files for --ca-cert tests (cross-platform)
- *(tests)* Use cross-platform temp dir for ca-cert directory test
- *(tests)* Add process ID to temp filenames to prevent race conditions
- *(tests)* Use tempfile crate for guaranteed unique temp files
- *(ci)* Lower coverage threshold to 65% for realistic targets
- *(ci)* Reduce auto-merge check count to 1
- *(ci)* Sync local CI with GitHub CI failures
- *(clippy)* Address all pedantic clippy warnings
- *(history)* Handle entries with empty timestamp in show()
- *(ci)* Resolve clippy pedantic errors and Windows test failures
- *(ci)* Handle git-cliff parse warnings and skipped security jobs
- *(ci)* Set GH_TOKEN for changelog PR creation
- *(ci)* Continue-on-error for changelog PR (org restricts GITHUB_TOKEN)
- *(ci)* Resolve rustfmt, theme test, scorecard; prevent future failures
- *(ci)* Pin rustfmt version, handle Windows file storage test
- *(ci)* Make rustfmt non-blocking (cross-platform diff)
- *(ci)* Continue-on-error at job level for Security Scorecard
- *(ci)* Upgrade codeql-action to v4, guard post-scorecard steps

### 📚 Documentation

- Update README with new output formats and dashboard examples
- Add direct download links, platform notes, and verification steps to installation instructions

### 🚜 Refactor

- Resolve audit findings — CHANGELOG, SECURITY.md, and --dry-run flag
- *(tests)* Rename clone tests to copy for accuracy
- SOLID architecture overhaul with dependency injection

### ⚙️ Miscellaneous Tasks

- *(develop)* Bump to v0.8.0 development
- Add staging to CI trigger branches
- Add advisory ignore placeholders in deny.toml
- Remove .qwen folder from repository
- Add .qwen to gitignore
- Apply whitespace and formatting fixes
- Remove clippy-pedantic job to sync CI with local
- Apply rustfmt whitespace fixes to man page
- Update Homebrew tap to mapleDevJS/homebrew-netspeed-cli
- Trigger CI rerun with changelog fix
- Remove .qwen folder from repository tracking

### 🛡️ Security

- Bump to v0.9.0

### 💼 Other

- *(staging)* Integrate TLS configuration and automation tooling
## [0.7.0] - 2026-04-07

### 🚀 Features

- *(ui)* Add dashboard format, bar charts, and UX improvements
- Merge develop UI dashboard features into master
- Merge staging to master for v0.7.0 release

### 🐛 Bug Fixes

- Restore main() function call in release.sh
- *(dashboard)* Fix broken box layout, alignment, and add overall rating
- *(tests)* Correct upload failure assertion for HTTP 500 responses

### 📚 Documentation

- *(readme)* Add dynamic version badges (crates.io, GitHub, Homebrew)
- Add code of conduct and contributing guidelines

### ⚙️ Miscellaneous Tasks

- Update formula to v0.6.0
- *(deps)* Bump actions/download-artifact from 4 to 8 (#14)
- Sync develop with master v0.6.0
- *(develop)* Bump to v0.7.0-SNAPSHOT
- *(release)* Bump to v0.7.0
- *(homebrew)* Update formula to v0.7.0
- *(develop)* Bump to v0.8.0-SNAPSHOT
- *(ci)* Update completions, man page, and track bandwidth_loop module
- *(release)* Bump to v0.7.0
## [0.6.0] - 2026-04-06

### 🐛 Bug Fixes

- *(benchmarks)* Use std::hint::black_box for criterion 0.8 compat

### 📚 Documentation

- *(changelog)* Add dependency updates and benchmark fixes

### ⚙️ Miscellaneous Tasks

- Update formula to v0.5.1
- Bump actions/upload-artifact from 4 to 7 (#1)
- *(release)* Bump to v0.6.0

### 💼 Other

- Bump clap_mangen from 0.2.33 to 0.3.0 (#5)
- Bump quick-xml from 0.37.5 to 0.39.2 (#9)
- Bump criterion from 0.5.1 to 0.8.2 (#8)
## [0.5.1] - 2026-04-06

### 🐛 Bug Fixes

- Resolve docs.rs build failure by skipping file generation on docs.rs

### ⚙️ Miscellaneous Tasks

- Update formula to v0.5.0
- *(release)* Bump to v0.5.1
## [0.5.0] - 2026-04-06

### 🐛 Bug Fixes

- Make GitHub release creation idempotent
- Restore main() function call in release.sh

### 📚 Documentation

- Add CHANGELOG.md

### ⚙️ Miscellaneous Tasks

- Add develop to CI triggers and update formula to v0.3.0
- *(release)* Bump to v0.5.0
## [0.3.0] - 2026-04-05

### 🚀 Features

- Add latency under load, jitter, peak speeds, and connection rating

### 🐛 Bug Fixes

- Update edition to 2024, fix test version assertion, resolve clippy warnings
- Resolve rustfmt edition 2024 formatting and fix brew-audit CI job

### 📚 Documentation

- Improve Homebrew installation instructions with clearer tap workflow
- Update README with new features and correct examples

### 🧪 Testing

- Add formatter helper tests and mock network tests

### ⚙️ Miscellaneous Tasks

- Update Homebrew formula to v0.2.2
- Remove dead flags and share feature
- Remove unused dependencies
- Improve Homebrew compliance and CI workflow
- Regenerate completions and man page
- Bump version to 0.3.0
## [0.2.2] - 2026-04-04

### 🐛 Bug Fixes

- Switch from native-tls to rustls-tls for cross-platform compatibility
## [0.2.1] - 2026-04-04

### 🐛 Bug Fixes

- Remove unused deps, add native-tls for Linux compatibility
## [0.2.0] - 2026-04-04

### 💼 Other

- V0.2.0 - CI/CD, accurate speed measurement, crates.io ready
## [0.1.3] - 2026-04-04

### 💼 Other

- V0.1.3
## [0.1.2] - 2026-04-04

### 🐛 Bug Fixes

- Resolve download speed always returning 0

### 💼 Other

- Version 0.1.1 -> 0.1.2
## [0.1.1] - 2026-04-04

### 🐛 Bug Fixes

- Resolve XML parse error and fix output formatting

### 💼 Other

- Version 0.1.0 -> 0.1.1
## [0.1.0] - 2026-04-04
<!-- generated by git-cliff -->
