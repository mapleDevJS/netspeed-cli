# netspeed-cli

Command line interface for testing internet bandwidth using speedtest.net

[![Crates.io](https://img.shields.io/crates/v/netspeed-cli.svg)](https://crates.io/crates/netspeed-cli)
[![GitHub Release](https://img.shields.io/github/v/release/mapleDevJS/netspeed-cli?label=github&sort=semver)](https://github.com/mapleDevJS/netspeed-cli/releases)
[![Homebrew Tap](https://img.shields.io/badge/homebrew-tap-orange?logo=homebrew)](https://github.com/mapleDevJS/homebrew-tap)
![License](https://img.shields.io/badge/license-MIT-blue.svg)
[![OpenSSF Best Practices](https://www.bestpractices.dev/projects/18288/badge)](https://www.bestpractices.dev/projects/18288)

> **Windows testers wanted (10 minutes).** Have Windows 10 or 11 on an x64 PC? Try a fresh install and one run in Windows Terminal. No Rust or coding needed. [Share how it went in Discussion #200](https://github.com/mapleDevJS/netspeed-cli/discussions/200).

[![Support Netspeed CLI with a one-time tip on Ko-fi](https://img.shields.io/badge/Support_on_Ko--fi-8B2942?style=for-the-badge&logo=kofi&logoColor=white)](https://ko-fi.com/netspeedcli)

One-time tips help test releases across platforms. Netspeed CLI stays free.

## Quick start

Install from crates.io and run a test:

```bash
cargo install --locked netspeed-cli
netspeed-cli
```

For JSON output suitable for scripts, run `netspeed-cli --format json`.
By default, live tests use Speedtest.net for server discovery and contact the
selected test server, which may be run by a third party. Before using these
services for business or automated monitoring, check the
[Speedtest Terms of Use](https://www.speedtest.net/about/terms) and any terms set
by the server operator, and obtain any required permission. The MIT License covers
this software, not those services. Successful interactive test results are stored
locally; see [Privacy](#privacy) for details.

Use the default command for a report with latency, download and upload cards,
`--format detailed` for the full report, `--format compact` for a short summary with ratings, or `--format json` when another program will read
the result.

In a compatible interactive terminal, a live display appears automatically on stderr. It shows the current phase, the same latency, download and upload cards as the final report, a chart of the current transfer, a progress bar, elapsed and transferred data, and available connection context; finished cards stay visible while later phases run. The temporary view clears before the final report is written to scrollback. Use
`--no-live-ui` to suppress it; redirected output and machine-readable formats
do not receive progress rendering. Set `PREFER_REDUCED_MOTION=1` to disable
live refreshes and use static output. Press `Ctrl+C` to interrupt a test; the process exits with
status 130 after cancelling the active operation.

## Contents

- [Quick start](#quick-start)
- [Overview](#overview)
- [Trust signals](#trust-signals)
- [Adoption](#adoption)
- [Installation](#installation)
- [System requirements](#system-requirements)
- [Usage](#usage)
- [Options](#options)
- [Configuration file](#configuration-file)
- [User profiles](#user-profiles)
- [Output formats](#output-formats)
- [Features](#features)
- [Library API](#library-api)
- [Building from source](#building-from-source)
- [Privacy](#privacy)
- [Verification](#verification)
- [Terminal UI scorecard](docs/terminal-ui-scorecard.md)
- [Terminal UI usability study](docs/terminal-ui-usability-study.md)
- [Security](#security)
- [License and contributions](#license-and-contributions)

## Overview

netspeed-cli is a Rust-based command line tool for estimating internet bandwidth using speedtest.net servers. It reports measured latency, throughput, jitter, and related diagnostics, plus profile-based grades and interpretations. Results describe a short test against selected third-party servers; they are not a certification of sustained service performance.

Runtime behavior highlights:
- CLI configuration precedence is `CLI flags > config file > built-in defaults`.
- Speedtest server URLs from the speedtest.net JSON server list are normalized internally, so latency, download, and upload endpoints are derived from the same canonical server definition.
- Corrupted local history files fail safely instead of being silently overwritten.
- Human-readable formats output to **stderr** (so they don't interfere with pipes); machine-readable formats (JSON, JSONL, CSV) output to **stdout**.

### Measurement limits

Download and upload each warm connections for up to one second (16 MiB total), then measure for up to five seconds (256 MiB total). Upload payloads adapt from 200 KB to 2 MB to reduce request overhead. These caps apply across all streams, including `--single`; hitting a data cap ends the phase early. Download bytes are capped as response chunks arrive. Warm-up is excluded from measured bytes and samples. Upload bytes are counted as HTTP consumes request-body chunks, excluding warm-up traffic; at least one request must complete successfully. Slow requests are cancelled at the phase deadline.

For gigabit+ measurements, `--protocol raw` selects the Speedtest.net raw TCP socket transport on the server URL's port (8080 when the URL has none); HTTP remains the default. Raw mode fails with a diagnostic if the socket endpoint is unavailable. `--protocol auto` tries raw TCP and prints a warning before falling back to HTTP. Raw TCP is opt-in because server and network support varies.

Use `--duration 30s` to run each measurement phase for that wall-clock duration, or `--unlimited-bytes` to remove the byte cap while retaining a 120 second safety timeout. Duration runs also have a 120 second hard ceiling. These modes can transfer substantially more data and are intended for controlled sustained-throughput tests. Example: `netspeed-cli --protocol raw --duration 30s`.

### Measurement methodology

Warm-up traffic is excluded from measurement. Throughput is sampled at intervals during the measurement phase, including zero-throughput stalls. The report keeps the phase average (total measured bytes × 8 divided by the measurement time, `*_avg_bps`; not the mean of the interval samples) for compatibility, and reports the median, P90, peak, sample count, and a sustained headline. Sustained throughput sorts the interval samples, discards the bottom 30% and top 10%, then takes the median of the remaining middle band. With fewer than five samples it falls back to the median. Confidence is low when fewer than ten samples are available, the 256 MiB byte cap ended the phase, or a stream failed; capped phases therefore explicitly warn that the limit constrained the evidence. These statistics describe the observed run and are not a guarantee of long-term service performance.

JSON/JSONL preserve the existing fields and add `transport`, `download_sustained_bps` / `upload_sustained_bps`, median and P90 fields, per-phase sample counts and confidence, and per-phase `termination_reason` (`max_bytes`, `duration`, or `safety_timeout`). `sustained_bps` and `median_bps` are download aliases for consumers that want the headline metric without a direction prefix. Prefer sustained throughput for the headline; `download` / `upload` and `*_avg_bps` remain the phase average (bit/s) for backward compatibility.

Latency under load is measured concurrently with each transfer, and reported durations include setup and upload warm-up. Speeds, ping, jitter, and transfer diagnostics are measurements from this run; grades, ratings, and the short conclusion are calculations that depend on the selected profile and are not provider-certified service grades.

The full definitions live in [`docs/METHODOLOGY.md`](docs/METHODOLOGY.md). **Current methodology version: 2.1.0.** Every JSON, JSONL, and CSV result carries it as `methodology_version`, the human-readable report shows it in the footer, and `netspeed-cli --methodology` prints it. Breaking changes to a metric definition bump the major version and are announced in the [changelog](CHANGELOG.md).

## Trust signals

netspeed-cli is a young, community-maintained project and is not certified by anyone. These three things let you check its claims instead of taking them on trust:

| Signal | What it is | Where |
|---|---|---|
| **Versioned methodology** | Exactly how each metric is measured, how grades are computed, and where the approach differs from Ookla's. Every result names the version it was produced under. | [`docs/METHODOLOGY.md`](docs/METHODOLOGY.md) |
| **Shareable, verifiable results** | `--share` publishes a result to a result service you choose, or writes a self-contained HTML report with a SHA-256 content hash and an optional Ed25519 signature. Opt-in; nothing is uploaded or written without it. | [Sharing a result](#sharing-a-result), [`docs/SHARE_SERVER.md`](docs/SHARE_SERVER.md) |
| **Transparent benchmarks** | A reproducible harness comparing netspeed-cli with `iperf3` on a controlled link, publishing raw data and the cases where netspeed-cli loses. | [`benchmarks/`](benchmarks/README.md), [`benchmarks/RESULTS.md`](benchmarks/RESULTS.md) |

The published benchmark ([`benchmarks/RESULTS.md`](benchmarks/RESULTS.md)) is a loopback comparison on one macOS host. With one stream per tool, netspeed-cli's raw transport read **lower** than `iperf3` (82.5 % download, 75.6 % upload; upload was 43.4 % before a raw-upload fix), and the results page lists that and every other unfavorable finding with the raw data. It also records that its first run was not like-for-like and was corrected. It shows repeatability, not equivalence: nothing here claims that netspeed-cli's numbers match `iperf3`, Ookla Speedtest, or any other tool. Grades are heuristic interpretations, not provider-certified.

## Adoption

Download counts are dated platform counters, not unique installs or users. The dated baseline, with its commands and limitations, is in [`docs/ADOPTION.md`](docs/ADOPTION.md). Homebrew tap install counts are not available.

## Installation

### Homebrew (macOS/Linux) - Recommended

```bash
# Add the tap (one-time)
brew tap mapleDevJS/tap

# Install netspeed-cli
brew install mapleDevJS/tap/netspeed-cli
```

> **Note:** After adding the tap, you can use `brew install netspeed-cli` for all future installations and updates.
>
> **Upgrading from the old tap?** Run `brew untap mapleDevJS/netspeed-cli && brew tap mapleDevJS/tap`, then `brew reinstall netspeed-cli`.

### Cargo

```bash
cargo install --locked netspeed-cli
```

### Direct Download

Pre-built binaries are available for download at:
[https://github.com/mapleDevJS/netspeed-cli/releases/latest](https://github.com/mapleDevJS/netspeed-cli/releases/latest)

### From source

```bash
git clone https://github.com/mapleDevJS/netspeed-cli.git
cd netspeed-cli
cargo build --release
./target/release/netspeed-cli
```

> **Note:** The CLI is officially supported on macOS 12+, Linux (kernel 5.4+), and Windows 10+. While it may work on other Unix-like systems, it's not guaranteed.

## System Requirements

| Requirement | Details |
|-------------|---------|
| **OS** | macOS 12+, Linux (kernel 5.4+), Windows 10+ |
| **Rust** | 1.86+ (for building from source) |
| **Terminal** | Any Unicode-capable terminal (UTF-8) |
| **Network** | Internet access to speedtest.net servers |
| **Architecture** | x86_64, aarch64 (Apple Silicon, ARM Linux) |

> **Note:** The human-readable UI uses Unicode box-drawing characters and optional emoji. Use `NO_COLOR=1`, `--no-emoji`, `--minimal`, or `--no-live-ui` for less decorated output. `--minimal --no-live-ui` prints a linear, ASCII report with labeled measurements and profile-based assessment; native screen-reader behavior still needs owner verification in the [terminal UI acceptance checklist](docs/terminal-ui-native-acceptance.md).

## Usage

```bash
$ netspeed-cli --help
```

### Basic Usage

Test your connection automatically:

```bash
netspeed-cli
```

Automatic selection probes up to 20 candidates, with five concurrent probes and a four-second selection deadline, then chooses the healthy server with the lowest measured latency. Candidates are shortlisted by distance when client location is available. If location lookup fails, candidates are spread across the server list; distance is shown as `unknown`, JSON uses `null`, and CSV leaves the distance field empty.

Test against a specific server:

```bash
netspeed-cli --server 1234
```

Output in JSON format:

```bash
netspeed-cli --format json
```

Output in CSV format:

```bash
netspeed-cli --format csv
```

Test download speed only:

```bash
netspeed-cli --no-upload
```

View test history:

```bash
netspeed-cli --history
```

Use a user profile:

```bash
netspeed-cli --profile gamer
```

Show config file location:

```bash
netspeed-cli --show-config-path
```

### Self-hosted Probe (experimental)

`netspeed-probe` is a separate, bounded HTTP endpoint in this repository. `--probe-url`
measures latency, download and upload against it:

```bash
cargo build --release -p netspeed-probe
./target/release/netspeed-probe &            # listens on 127.0.0.1:8787 only
netspeed-cli --probe-url http://127.0.0.1:8787
```

The result describes the path to that Probe, not your internet connection, and loopback
speeds are not internet speeds. In Probe mode netspeed-cli does not request the speedtest.net
server list, your location or your IP, does not fall back to speedtest.net, and follows no
redirects and uses no proxy. Human output and JSON name the Probe (`probe` object in JSON);
location fields are empty or `null`. It requires `--protocol http`, and conflicts with `--list`,
`--server`, `--exclude` and `--share`. Stage 1 has been tested on one machine over loopback
only; see [netspeed-probe/README.md](netspeed-probe/README.md) for the default limits, start and
stop instructions, and failure behavior. The default mode is unchanged.

### Interactive session

`--interactive` opens a full-screen session for running tests repeatedly without
re-invoking the command each time:

```bash
netspeed-cli --interactive
```

Press `R` to run a test and watch it live; `Esc` cancels a running test; `R` again reruns
once a test finishes; `?` toggles a help overlay listing the keys; `Q` or Ctrl+C quits,
cancelling a running test first. The server, Probe URL, profile, protocol, duration and
skipped-phase options all apply to every run the same way they do to a one-shot run, and a
finished run is saved to history unless history is turned off. The session always shows the
card report regardless of `--format` or a config file's `format` key — a format set only in
the config file is ignored, not refused. Below 80x24 columns it asks you to enlarge the
terminal instead of drawing the session; a run already in progress keeps going in the
background while you resize.

It needs a real terminal on both input and output, and refuses to start — with a
configuration error, not a usage error — together with `--quiet`, `--list`, `--history`,
`--share`, or a machine-readable format passed on the command line (`--format`, `--json`,
`--csv`, `--simple`). See [docs/adr/0001-opt-in-interactive-session.md](docs/adr/0001-opt-in-interactive-session.md)
for why this is a second, Ratatui-based renderer instead of extending the one-shot live
display, and [docs/terminal-ui-verification.md](docs/terminal-ui-verification.md) for how it
was verified.

## Options

| Option | Description |
|--------|-------------|
| `--no-download` | Skip download test; a bare switch enables skipping, and explicit `true`/`false` values are also accepted |
| `--no-upload` | Skip upload test; a bare switch enables skipping, and explicit `true`/`false` values are also accepted |
| `--single` | Use single connection |
| `--bytes` | Display values in bytes instead of bits |
| `--format TYPE` | Output format: `json`, `jsonl`, `csv`, `minimal`, `simple`, `compact`, `detailed`, `dashboard` (supersedes `--json`, `--csv`, `--simple`) |
| `--json` | Legacy alias for `--format json` |
| `--csv` | Legacy alias for `--format csv` |
| `--simple` | Legacy alias for `--format simple` |
| `--minimal` | Use an ASCII/plain report without Unicode box-drawing characters; non-ASCII server text uses `?`. Distinct from `--format minimal` |
| `--csv-delimiter CHAR` | CSV delimiter character: `,`, `;`, `\|`, or tab (default: `,`) |
| `--csv-header` | Include CSV header row |
| `--quiet` | Suppress all progress output (for cron jobs / CI). Warnings and errors still go to stderr |
| `--no-live-ui` | Disable automatic interactive progress rendering |
| `--list` | List available servers |
| `--server ID` | Test against specific server (can be used multiple times) |
| `--probe-url URL` | Measure a self-hosted [Netspeed Probe](netspeed-probe/README.md) (plain `http` URL, for example `http://127.0.0.1:8787`) instead of speedtest.net. No speedtest.net request and no fallback; see [Self-hosted Probe](#self-hosted-probe-experimental) |
| `--exclude ID` | Exclude server from selection (can be used multiple times) |
| `--protocol PROTO` | Transfer protocol: `http`, `raw`, `auto` (default: `http`). `raw` uses the speedtest.net socket protocol on the server's port (8080 by default) for gigabit-class links; `auto` tries raw first and falls back to HTTP with a warning |
| `--duration DURATION` | Run each measurement phase for a fixed time (for example `10s`, `30s`), instead of the default 256 MiB byte cap; capped at 120 seconds |
| `--unlimited-bytes` | Remove the 256 MiB byte cap; a 120-second safety timeout still applies |
| `--source IP` | Bind to source IP address |
| `--timeout SEC` | HTTP timeout in seconds (default: 10, range: 1-300). Limits each HTTP request; in the download test, only how long the server may send nothing |
| `--theme THEME` | Color theme: `dark`, `light`, `high-contrast`, `monochrome` (default: `dark`) |
| `--profile PROFILE` | User profile: `power-user`, `gamer`, `streamer`, `remote-worker`, `casual` (default: `casual`) |
| `--no-emoji` | Disable emoji indicators in output; `--no-emoji=false` overrides `no_emoji` in the config file |
| `--ca-cert PATH` | Path to custom CA certificate file (PEM/DER) |
| `--tls-version VERSION` | Minimum TLS version: `1.2` or `1.3` |
| `--restrict-tls-domains` (`--pin-certs` alias) | Allow TLS connections only to speedtest.net and ookla.com domains, with normal certificate validation; does not restrict plain HTTP |
| `--methodology` | Print the measurement methodology version and where to read it, then exit |
| `--share[=MODE]` | Share the result after the test: `auto` (default; upload if an endpoint is configured, else write a local report), `local` (always write a hashed HTML report), or `url` (require a permalink). Opt-in; see [Sharing a result](#sharing-a-result) |
| `--share-endpoint URL` | Base URL of a self-hosted result service (also `share_endpoint` in the config file). There is no default |
| `--share-out PATH` | Where the local report is written (a file, or a directory; default: current directory) |
| `--share-anonymize` | Redact IP, ISP, approximate location, server host and server distance from the shared result |
| `--share-sign-key PATH` | Ed25519 private key (PKCS#8 PEM) used to sign the content hash (also `share_sign_key` in the config file) |
| `--history` | Show test history with sparkline trends |
| `--show-history-path` | Print the path to the local history file and exit |
| `--no-history` | Run the test without saving its result |
| `--dry-run` | Show test configuration without running the test |
| `--show-config-path` | Print the config file path and exit |
| `--strict-config` | Fail when configuration validation reports errors; warnings remain nonfatal and are reported |
| `--generate-completion SHELL` | Generate shell completion script |
| `--interactive` | Open a full-screen interactive session to run and cancel tests; see [Interactive session](#interactive-session) |
| `--version` | Show version |

## Configuration File

netspeed-cli can be configured via a TOML file. Use `--show-config-path` to find the platform-specific location.

```bash
netspeed-cli --show-config-path
```

Precedence: `CLI flags > config file > built-in defaults`. A flag you type wins over the same
setting in the file, even when its value is the default. Different settings can still interact: `duration`
in the file wins over `--unlimited-bytes`, and `--minimal` changes the report only in the `detailed` format. Without a `format`, it selects that
format's linear report.

An invalid value is reported and only that key is ignored; with `strict = true` or
`--strict-config` the run fails instead. An invalid `tls_version` or `pin_certs` always stops
the run. So does a file that cannot be parsed if it mentions either key outside a comment line.
So does a file that is there but cannot be read, because the file may contain TLS settings. Examples are a
file without read permission, a folder in its place, a broken symbolic link, or a config folder without
access. `--show-config-path` still works in these cases, and so does `--history` if the saved results can
be read. A missing file is not a problem.
An unknown key is reported and ignored in both modes.
When the file selects `json` or `jsonl`, failures are also reported as JSON, except for
command-line usage errors, which happen before the file is read, and a file that cannot be read or parsed.

### Example `config.toml`

```toml
# Test selection
no_download = false
no_upload = false
single = false
timeout = 10

# Output
format = "detailed"          # json, jsonl, csv, minimal, simple, compact, detailed, dashboard
bytes = false
theme = "dark"               # dark, light, high-contrast, monochrome
profile = "casual"           # power-user, gamer, streamer, remote-worker, casual (default: casual)
no_emoji = false
quiet = false

# CSV
csv_delimiter = ","
csv_header = false

# TLS
ca_cert = "/path/to/ca.pem"
tls_version = "1.2"
pin_certs = false # Legacy config key for TLS domain restriction

# Sharing (only used when --share is passed; the file never enables sharing by itself)
# share_endpoint = "https://share.example"   # self-hosted result service; no default
# share_sign_key = "/path/to/signing-key.pem" # Ed25519 PKCS#8 PEM
# share_anonymize = false

# Strict mode (validation errors fail; warnings remain nonfatal)
strict = false
```

## User Profiles

Profiles change scoring weights, grading thresholds, and the wording of the conclusion. Every profile shows the same sections. Use `--profile` or set `profile` in the config file.
Human-readable results identify the active profile. Grades depend on the profile,
so results from different profiles are not directly comparable.

| Profile | Description | Notes |
|---------|-------------|-------|
| `power-user` | Balanced grading | Similar weight on every metric; strictest speed thresholds |
| `gamer` | Optimized for gaming quality | Higher weight on ping and jitter; strict latency thresholds |
| `streamer` | Optimized for streaming quality | Higher weight on download speed |
| `remote-worker` | Optimized for remote work/video calls | Higher weight on upload speed |
| `casual` | Everyday use (default) | Relaxed thresholds |

Profiles are case-insensitive. Aliases: `poweruser`, `remote`, `remoteworker`.

## Output Formats

### Dashboard (default)

The card report, which plain `netspeed-cli` prints. Latency, download and upload each have a card with
a grade, followed by the overall grade, the active profile and a
[plain-sentence summary](docs/METHODOLOGY.md#plain-sentence-summary). The details list:

- latency under load, with the latency added over the idle value
- throughput over time
- data used
- the comparison with your recent average, once the local history holds at least two earlier runs in
  that direction. It compares the speed the cards show, over up to the last 20 runs from the same
  methodology major version; Probe runs are compared only with runs against the same Probe.

```
  ▂▄▆█ netspeed                                               Example Fiber, Springfield (12.0 km)

  ╭─ Latency ────────────── A+ ─╮ ╭─ ↓ Download ─────────── A+ ─╮ ╭─ ↑ Upload ───────────── A+ ─╮
  │ 9.2 ms                      │ │ 612.4 Mb/s                  │ │ 268.1 Mb/s                  │
  │ jitter 1.4 ms               │ │ peak 648.0 Mb/s             │ │ peak 281.7 Mb/s             │
  ╰─────────────────────────────╯ ╰─────────────────────────────╯ ╰─────────────────────────────╯

  A+  Exceptional  for a casual user
  Fast and steady. Latency rises during uploads, so calls may lag while files upload.

  ─────────────────────────────────────────────────────────────────────────────────────────────────
  Latency under load      ↓ 14.6 ms (+5.4)   ↑ 41.0 ms (+31.8)
  Download over time      ▂▄▅▆▆▆▇▇▇▇█████▇█████▇███▇███████████▇▇▇████████
  Upload over time        ▂▄▅▆▆▇▇▇▇█▇▇███▇▇▇██████▇▇███▇▇▇▇█▇██▇██▇██▇█▇██
  Data used               740.1 MB down, 318.5 MB up
  Compared with usual     ↓ 21% faster   ↑ 11% faster   (average of last 7 runs)
  ─────────────────────────────────────────────────────────────────────────────────────────────────
```

The example uses made-up data. Narrow terminals stack the cards, and terminals shorter than 12 rows get
plain lines. A card without a value says `skipped`, `failed` or `unavailable`; a measured zero shows as
`0.00 Mb/s`. Download is blue and upload orange in the color themes, and each also has an arrow and a
label. A Probe run is labelled as a path rating.

The live display appears automatically during measurements in compatible terminals;
`--format dashboard` selects the final report format. No extra flag is needed to enable live rendering.
Temporary live rows clear before the report is written to normal scrollback.

### Compact

Key metrics with quality ratings between simple and detailed:

```
Profile: casual

  TEST RESULTS
  Overall: Good

  Latency        12.1 ms    (Good)
  Download     450.23 Mb/s  (Excellent)
  Peak         520.10 Mb/s
  Upload      120.45 Mb/s   (Good)

  Download: 14.6 MB in 3.2s
  Upload: 4.1 MB in 2.1s
  Total time: 5.3s
```

### Detailed

`--format detailed` prints the full report. It presents overall grading,
download and upload speeds and peaks, server context, transfer totals, elapsed
time, and completion timestamp. Ping, jitter, packet loss, latency under load,
bufferbloat, and throughput variation appear when measured.

A short deterministic conclusion uses the selected profile and existing grades
to summarize the available measured results. The grade and conclusion are
profile-based interpretations, not additional measurements or provider-certified
service ratings. The plain report names the selected profile; the full report
labels its profile-specific conclusion as an interpretation when available. The
conclusion makes no additional network requests.
Missing and skipped measurements remain distinct from successful zero throughput.
Jitter is the mean absolute difference between consecutive successful pings.
When two or more pings succeed, JSON/JSONL output and the Rust `TestResult` include
`ping_ci_95`, a 95% confidence interval for the mean latency in milliseconds.
A completed transfer with a `reason` in its phase report used fewer streams
successfully than were started. The CLI retains the measured speed, prints the
degradation in human reports, and reports it on stderr for CSV.
Use `--bytes` for byte-based speed units or `--minimal` for a linear ASCII/plain
report. It labels measured fields and identifies the profile used for grades and
interpretation. VoiceOver-specific acceptance is deferred; the project makes no
claim that this report is supported by VoiceOver.

Actual fixture output and verification limits are recorded in
[terminal UI verification](docs/terminal-ui-verification.md).

> **Tip:** Use `--no-download` or `--no-upload` to skip a phase. Skipped tests show `-- (skipped)` in the output.

### Simple

```
Profile: casual
Latency: 5.2 ms | Download: 450.23 Mb/s | Upload: 120.45 Mb/s
```

### Minimal

Ultra-compact single line for status bars and scripts:
```
B+  450.2v  120.5^  12ms
```

### JSON

One-line JSON object:
```json
{"status":"ok","methodology_version":"2.1.0","server":{"id":"1234",...},"ping":5.2,"download":450230000,"phases":{"ping":{"state":"completed"},"download":{"state":"completed"},"upload":{"state":"completed"}}}
```

Runtime failures in JSON mode also emit a JSON object with a stable error envelope and a non-zero exit code:
```json
{"status":"error","exit_code":69,"timestamp":"2026-04-18T12:00:00Z","error":{"code":"download_failed","category":"network","message":"Download test failed: all streams failed","suggestion":"Try with --single for a simpler test."}}
```

When the underlying cause is not already part of `message` (for example a connection reset behind
"error sending request"), the error object also carries `causes`, a list of those messages, outermost
first. The field is omitted when there is nothing to add. Human output prints the same lines as
`Caused by:`.

### JSONL

JSON Lines format - one JSON object per line, ideal for logging:
```json
{"server":{"id":"1234",...},"ping":5.2,"download":450230000,...}
{"server":{"id":"1234",...},"ping":4.8,"download":445000000,...}
```

On failure, JSONL emits a single error object line with the same schema as JSON mode.
Successful JSON and JSONL payloads also include per-phase state so scripts can distinguish completed phases from user-skipped phases without inferring from missing metrics.

### CSV

```
Server ID,Sponsor,Server Name,Timestamp,Distance,Ping,Jitter,Packet Loss,Download,Download Peak,Upload,Upload Peak,IP Address,Methodology Version
1234,Rogers,Toronto,2026-04-04T12:00:00Z,12.0,5.2,1.3,0.0,450230000.0,520100000.0,120450000.0,145800000.0,192.168.1.1,2.1.0
```

`Methodology Version` is the last column, added in 0.14.0. Parsers that read columns by position are unaffected as long as they ignore extra trailing columns.

## Sharing a result

`--share` is opt-in. Without it, nothing is uploaded and no file is written, and the standard output of every format is unchanged apart from the `methodology_version` field.

```bash
netspeed-cli --share=local                     # write a self-contained HTML report, print its path
netspeed-cli --share=local --share-sign-key signing-key.pem
netspeed-cli --share --share-endpoint https://share.example   # upload, print a permalink
netspeed-cli --share=url --share-endpoint https://share.example --share-anonymize
```

- **Local report.** One HTML file with no external assets and no scripts. It embeds the exact result, its SHA-256 content hash, an optional Ed25519 signature and public key, and step-by-step verification commands. The same result always produces the same hash.
- **Permalink.** The result is uploaded to a result service you configure and a stable read-only URL is printed. There is no default service and the project does not run one; anyone can self-host one by implementing [`docs/SHARE_SERVER.md`](docs/SHARE_SERVER.md).
- **Fallbacks.** `--share` with no endpoint writes a local report and says so. `--share=url` with no endpoint fails immediately, before the test starts. `--share` with an endpoint that fails also falls back to a local report with a warning.
- **Privacy.** Before sharing, a notice lists exactly what is included: measurements, test settings, server id, name, sponsor, country, host and distance, your public IP address, approximate location and ISP. `--share-anonymize` removes IP, ISP, location, server host and the distance to the server before the hash is computed. The timestamp is kept. ASN is not collected.
- **Output.** Notices and the resulting path or URL go to standard error, so `--format json --share=local` still prints clean JSON on standard output.
- **What a hash proves.** An unsigned report is tamper-evident only against accidental change, because anyone can recompute a hash after editing a file. A signature proves a holder of that key produced the report; compare the public key with one the signer published somewhere you trust. Neither proves the measurement was honest. Permalinks and reports are shared measurements, not certified evidence.

## Features

### Connection Quality Rating

An overall rating combining all metrics:

| Rating | Score | Description |
|--------|-------|-------------|
| Excellent | 90+ | Meets the highest profile targets |
| Great | 75-89 | Very good performance |
| Good | 55-74 | Solid everyday connection |
| Fair | 40-54 | Acceptable, some limitations |
| Moderate | 25-39 | Noticeable performance issues |
| Poor | <25 | Significant problems |

### Letter Grades (A+ to F)

Each metric receives a letter grade based on profile-aware thresholds. For example, the `gamer` profile requires lower latency for an A+ than the `casual` profile.

Grades and the overall rating are heuristics based on this project's targets and
the selected profile. They summarize measured results; they are not an ISP
service-level assessment or an Ookla-certified rating.

| Grade | Score Range |
|-------|-------------|
| A+ | 97+ |
| A | 93-96 |
| A- | 90-92 |
| B+ | 87-89 |
| B | 83-86 |
| B- | 80-82 |
| C+ | 77-79 |
| C | 73-76 |
| C- | 70-72 |
| D | 60-69 |
| F | <60 |

Grades are assigned to: ping, jitter, download speed, upload speed, bufferbloat, and stability (CV%).

### Latency Under Load

Measures ping latency during download and upload tests to show how your connection degrades under bandwidth saturation. The degradation percentage shows how much worse latency gets compared to idle:

- **< 25%**: Minimal impact -- great for gaming/calls while downloading
- **25-50%**: Moderate impact -- noticeable but manageable
- **> 50%**: Significant impact -- connection struggles under load

### Stability Analysis

Coefficient of Variation (CV%) measures how consistent your speeds are during a test:

- **< 3%**: Very stable
- **3-8%**: Stable
- **> 8%**: Variable

### Peak Speeds

Shows the maximum burst speed observed during each test phase, helping you understand your connection's capacity beyond just the average.

### Test History

Results are automatically saved after a successful test (up to 100 entries). View with `--history`.

- **Sparkline trends**: visual trend of download/upload speeds across the last 20 tests
- **Atomic writes**: temp file written first, then renamed; previous valid file rotated to `history.json.bak`
- **Corruption recovery**: corrupt primary file is preserved as `history.json.corrupt` before recovery from backup

**To disable history**: use `--no-history` for one run or set `no_history = true` in the configuration file. Machine-readable formats (`--format json`, `--format jsonl`, `--format csv`) skip history saving automatically.

## Building from Source

### Requirements

- Rust 1.86+
- cargo

```bash
cargo build --release
cargo test
```

## Library API

The command-line application is the primary interface. For Rust applications,
`api::run_speed_test` is the supported embedding entry point. Other module paths
remain public for source compatibility, but are unsupported implementation
details. New consumers should use `api`. The crate does not currently deprecate
these paths; any future breaking restriction will follow semver and include
migration guidance.

To run a complete test from an async application, use `TestOptions` and
`run_speed_test`. The function returns the report without printing or saving
history. It performs live network requests to speedtest.net:

```rust
use netspeed_cli::api::{run_speed_test, TestOptions, TestResult};

async fn measure() -> Result<TestResult, Box<dyn std::error::Error>> {
    let result = run_speed_test(TestOptions::default()).await?;
    Ok(result)
}
```

## Privacy

netspeed-cli stores test results locally for historical comparison. The following data is saved:

- **Server information**: name, sponsor
- **Test metrics**: ping, jitter, packet loss, download/upload speeds and peaks, latency under load (download/upload), timestamps
- **Client network details**: public IP address and approximate location, discovered through speedtest.net

**Storage location**: Platform-specific data directory (via the `directories` crate). Use `--show-history-path` to display the history file path. On Unix systems, the history file is created with `0o600` permissions (owner-only access).

**Network requests:** Discovery requests go to speedtest.net for the server list,
client IP address, and approximate location. The measurement then connects to
the selected speedtest servers, which may be operated by third parties. These
requests reveal your network address to those services. The CLI includes no
analytics, telemetry, or crash reporting.

**To disable history:** Use `--no-history` or set `no_history = true` in TOML.

**Sharing:** Nothing leaves your machine unless you pass `--share`. With `--share`, a result is uploaded only to the endpoint *you* configure, and the exact fields included are printed first (see [Sharing a result](#sharing-a-result)). `--share=local` writes a file and uploads nothing. Use `--share-anonymize` to redact your IP, ISP, approximate location, the server host, and the distance to the server.
Use `--no-history=false` to override that setting for one run. Machine-readable formats (`--format json`,
`--format jsonl`, `--format csv`) skip history saving automatically. The
library API also does not persist history.

## Verification

After installation, verify your installation worked correctly by running:
```bash
netspeed-cli --version
```
or
```bash
netspeed-cli --help
```

## Security

For security-related documentation and audit procedures, see [docs/security-audit.md](docs/security-audit.md).

To report a security vulnerability, please follow our [Security Policy](SECURITY.md#reporting-a-vulnerability).

## License and contributions

What is planned and what is out of scope: [ROADMAP.md](ROADMAP.md).

netspeed-cli is licensed under the MIT License - see [LICENSE](LICENSE). Every
existing release remains MIT forever.

That license applies to the software; it does not grant permission to use
Speedtest.net or third-party test servers (see [Quick start](#quick-start)). You do not
need to sign anything to use the software. If you want to contribute code,
documentation or other changes, you must agree to the
[Contributor License Agreement](CLA.md) first (a bot prompts you on your first pull
request). You keep your copyright; the CLA only lets the maintainer also offer the
code under other terms in the future. See [CONTRIBUTING.md](CONTRIBUTING.md).
