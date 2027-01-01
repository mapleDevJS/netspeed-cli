# netspeed-cli measurement methodology

**Measurement methodology version: 2.1.0.** Introduced in the crate release after 0.19.0; it
changes the confidence rule (see [Version history](#version-history)). Version 2.0.0 was introduced
in crate 0.16.0 and version 1.0.0 in crate 0.14.0.
This reference describes the implementation in the same tag or checkout as
this file. Source links below are relative to that revision. For historical
comparisons, see [the v0.14.1 source tree](https://github.com/mapleDevJS/netspeed-cli/tree/v0.14.1)
and [changes shipped in 0.15.0](#changes-shipped-in-0150).

JSON, JSONL, and CSV results carry `methodology_version`; human-readable
reports show it in the footer. `netspeed-cli --methodology` prints the
identifier and the documentation URL for the package's release tag. For a
development build, use this file in the exact checkout instead, and record
the commit alongside the package version. The version constant lives in
[`src/methodology.rs`](../src/methodology.rs).

## Contents

1. [Scope and status](#scope-and-status)
2. [Latency, jitter and packet loss](#latency-jitter-and-packet-loss)
3. [Download and upload](#download-and-upload)
   - [Termination](#termination)
4. [Sustained throughput](#sustained-throughput)
   - [Worked example](#worked-example)
5. [Reported fields and units](#reported-fields-and-units)
6. [Latency under load and bufferbloat](#latency-under-load-and-bufferbloat)
7. [Grades and ratings](#grades-and-ratings)
8. [Comparing runs](#comparing-runs)
9. [Known limitations](#known-limitations)
10. [Differences from Ookla Speedtest](#differences-from-ookla-speedtest)
11. [Validation: benchmark suite](#validation-benchmark-suite)
12. [Versioning and stability commitment](#versioning-and-stability-commitment)
13. [Changes shipped in 0.15.0](#changes-shipped-in-0150)
14. [Version history](#version-history)

## Scope and status

netspeed-cli is a community-maintained client for speedtest.net servers. It is
**not** affiliated with, endorsed by, or certified by Ookla. Results describe one
short test, from one vantage point, against one third-party server. They are
measurements of that run. They are not a guarantee or certification of the
service you pay for.

Two kinds of values appear in a report:

- **Measurements**: ping, jitter, packet loss, throughput (average, median, P90,
  peak, sustained), latency under load, sample counts, transport, and termination
  reason. These come directly from the run.
- **Interpretations**: letter grades, ratings, the overall grade, and the plain
  language conclusion. These are heuristics computed from the measurements and the
  selected profile (`--profile`). They are **not** provider-certified and are not
  an industry standard. Changing the profile changes the grade for the same
  measurements.

## Latency, jitter and packet loss

Implemented in [`ping_test`](../src/servers.rs)
and [`consecutive_jitter`](../src/servers.rs).

| Item | Definition |
|---|---|
| What is measured | Time from starting an HTTP `GET` for `latency.txt` until the response headers are available (the request's `send()` completes). The response body is never read. The timer stops before the status is checked. Idle and loaded latency use this HTTP probe even when transfers use raw TCP (`--protocol raw`). |
| Success | A response with a 2xx status. A transport error, a timeout, or a non-2xx status is a failed probe and its time is discarded. |
| Samples | 8 sequential requests (`ping_attempts`), no concurrency, no pause between them. |
| Warm-up | None. A request that has no pooled connection also pays connection setup (DNS, TCP, and TLS for `https` servers), so the first probe can read higher than the rest. |
| Headline `ping` | **Arithmetic mean** of successful samples, in milliseconds. Not the median or minimum. Successful sample times, in request order, are exposed as `ping_samples`. |
| `ping_ci_95` | Nominal two-sided 95% confidence interval for the mean of successful samples, in ms. Sample standard deviation (`n − 1`) and Student's t for `n − 1` degrees of freedom. Omitted with fewer than two successful samples. See [`compute_ci_95`](../src/types.rs). |
| Jitter | Mean absolute difference between **consecutive successful** samples, in request order (failed probes are skipped, not treated as gaps): `sum(abs(x[i+1] − x[i])) / (n − 1)`. Reported as `0` when exactly one probe succeeds. |
| Packet loss | `(8 − successful probes) / 8 × 100`. Despite its name, this legacy field is the share of **HTTP probes that failed**, not IP packet loss: TCP retransmits lost packets without failing a probe. Each failed probe adds 12.5 percentage points, so the only possible values are multiples of 12.5. |

If every probe fails, the run stops with an error: there is no ping result.

HTTP probe time includes server processing, HTTP framing and any connection setup
incurred by that request, so it reads higher than an ICMP or TCP round trip.

## Download and upload

Each transfer phase has a warm-up followed by a measurement window.

| Item | Definition |
|---|---|
| Transport | `transport` is `http` (default) or `raw_tcp`. `--protocol raw` uses the speedtest.net socket protocol (`HI`, `DOWNLOAD <n>`, `UPLOAD <n> 0`) on the server URL's port, which defaults to 8080. `--protocol auto` tries raw first and falls back to HTTP with a warning. The `transport` field records what was actually used. |
| Streams | 4 concurrent streams by default; 1 with `--single`. |
| Warm-up | Up to 1 second and 16 MiB in total (split evenly across streams). Warm-up bytes are never counted and never produce samples. HTTP warm-up runs on the same client, so the measurement can reuse its pooled connections. Raw TCP warm-up uses throwaway connections (see the clock row). |
| Measurement clock | Starts when the sampler is created, just before the measurement streams are spawned, and stops when every stream has finished ([`run_concurrent_streams`](../src/bandwidth_loop.rs)). **0.14.1:** with raw TCP, every measurement stream opened a **new** connection and performed the `HI`/`HELLO` handshake inside this window, so connection setup was included in the average and could produce zero-rate first samples. **Since 0.15.0:** raw TCP connections are opened and handshaken before the clock and the phase deadline start; HTTP is unchanged. |
| Sampling | A sample is taken when at least 50 ms have passed since the previous sample. The check runs whenever a stream records bytes and on a 50 ms timer (missed ticks are skipped). A sample is the bytes added across all streams since the previous sample × 8, divided by the actual elapsed time, in bit/s. Intervals are therefore **at least** 50 ms and not exactly equal. Zero-rate intervals are retained. See [`sample_interval`](../src/bandwidth_loop.rs). |
| Final interval | When the phase ends, the remaining interval is sampled if it lasted at least 50 ms. A shorter remainder is dropped (its bytes still count toward the average) unless the phase has no sample at all. See [`finish`](../src/bandwidth_loop.rs). |
| Average (`download`, `upload`, `*_avg_bps`) | Measured bytes × 8 divided by the measurement clock's elapsed seconds, in bit/s. Because intervals differ in length and a short tail is dropped, the average is in general **not** the mean of the samples. |
| Peak (`*_peak`) | The larger of the phase average and the highest sample. The highest sample is stored as whole bit/s (truncated). |
| HTTP download | Streams `random2000x2000.jpg` … `random4000x4000.jpg` responses (four sizes, rotating). Bytes are counted as response chunks arrive, capped at each stream's share of the byte cap. A request still in flight at the deadline is abandoned; bytes it already delivered stay counted. A stream that receives nothing for the whole `--timeout` (default 10 s) fails. |
| HTTP upload | `POST` to `upload.php`. The payload starts at 200,000 bytes, doubles after a request that took under 200 ms, halves (minimum 1,024 bytes) after one that took over 400 ms, and never exceeds 2,000,000 bytes. Measurement continues from the size reached in warm-up. Bytes are counted in 16 KiB chunks as the HTTP client consumes the request body, not when the server acknowledges. Bytes of a request cut off at the deadline stay counted. Each stream must complete at least one request. Each stream's deadline starts when that stream starts. |
| Raw download | **0.14.1:** `DOWNLOAD 1048576` commands (1 MiB, smaller at the end of a stream's budget). **Since 0.15.0:** 4 MiB per command. Bytes are counted as they are read from the socket. |
| Raw upload | **0.14.1:** `UPLOAD` commands carrying 512 KiB each. **Since 0.15.0:** the first command on each stream carries 512 KiB and later ones 4 MiB. Bytes are counted as they are written, in 64 KiB slices. Each command then waits for the server's `OK`, so smaller commands leave a fast link idle between round trips. |
| Failed stream | A stream whose transfer stops because of an error, or because the server closed the connection before the deadline without delivering all requested data (download) or confirming every command (upload). A stream cut off at the deadline has not failed, except when it received no data (download) or completed no request or command (upload). Bytes that a failed stream already moved stay counted. When every stream fails, the phase fails and reports no result. **Up to 0.19.0:** a raw TCP stream that broke after its first data was not reported as failed. |

See the transfer implementations in [`download.rs`](../src/download.rs),
[`upload.rs`](../src/upload.rs) and
[`transport.rs`](../src/transport.rs).

### Termination

The termination policy is chosen by
[`termination_policy`](../src/config/mod.rs):
`--duration` wins, then `--unlimited-bytes`, otherwise the default byte cap.

| Policy | Byte cap | Phase deadline | Safety threshold |
|---|---|---|---|
| Default | 256 MiB of measured bytes across all streams (also with `--single`) | 5 s | 30 s |
| `--duration <D>` | None | `D`, at most 120 s | 120 s |
| `--unlimited-bytes` | None | 120 s | 120 s |

Each stream stops at the phase deadline or when it reaches its share of the cap
(`cap / streams`), whichever comes first.

The reason is **inferred after the phase ends** from the measured bytes and the
measurement clock, in this order
([`termination_reason_for`](../src/transport.rs)):

| Reason | Rule |
|---|---|
| `max_bytes` | Default policy only: measured bytes ≥ `cap − (streams − 1)`. The allowance covers the remainder when the cap is divided across streams. |
| `safety_timeout` | Otherwise, the measurement clock reached the policy's safety threshold. |
| `duration` | Otherwise. |

What the reason tells you:

- `max_bytes` means the cap, not the clock, ended the phase: the window was
  shorter than configured. A transfer that averages about 430 Mbit/s consumes
  256 MiB in five seconds (256 × 2^20 × 8 / 5 ≈ 429.5 Mbit/s), so at higher rates
  the cap shortens the window.
- `duration` is the fallback. It is also reported when streams finish early for
  another reason (some streams fail after transferring data), so it does **not**
  prove that the full window elapsed. `phases.download.reason` /
  `phases.upload.reason` report failed streams.
- With `--duration 120s` or `--unlimited-bytes`, the deadline equals the 120 s
  safety threshold, so a normal finish reports `safety_timeout`.

The reason describes the measurement clock only. Server selection, idle latency and
warm-up add time to the overall run.

To collect a longer sample than the cap allows, set a fixed duration such as
`--duration 30s`. This removes the byte cap and can use substantially more traffic.

## Sustained throughput

Sustained throughput is the median of the middle band of the sorted
samples. It is meant to describe the rate the connection held once ramp-up and
dips are set aside, without letting bursts dominate. Read it alongside
the average and median to recognize runs with stalls or wide variation. Implemented in
[`calculate_percentile_metrics`](../src/task_runner.rs)
and [`percentile`](../src/task_runner.rs).

Let `n` be the number of measurement samples (warm-up produces none).

1. **Sort** the samples in ascending order. Index positions below are zero-based.
2. **Percentile.** For a sorted slice of length `m`, the percentile at fraction `p`
   is the element at index `round(p × (m − 1))`, where `round` takes halves
   **up** (away from zero). There is no interpolation: the result is always one of
   the samples.
3. **Reported median (`*_median_bps`)** is this percentile at `p = 0.5` over all
   `n` samples. For odd `n` it is the conventional median. For **even** `n`,
   `0.5 × (n − 1)` ends in `.5` and rounds up, so the reported value is the
   **upper** of the two middle samples, not their mean.
4. **Untrimmed P90 (`*_p90_bps`)** is the percentile at `p = 0.9` over all `n` samples.
5. **Sustained (`*_sustained_bps`).** For `n ≥ 5`, take the **inclusive** slice of
   sorted indices `lo ..= hi`, where `lo = ceil(0.3 × n)` and
   `hi = min(n − 1, floor(0.9 × n))`. Sustained is the percentile at `p = 0.5`
   within that slice (length `m = hi − lo + 1`): slice index `round(0.5 × (m − 1))`,
   so for an even `m` it is the **upper** of the two middle values, as for the
   reported median. This drops roughly the lowest 30% and at least the single
   highest sample. For `n < 5`, sustained equals the reported
   median. (The code also falls back to the median if `lo ≥ hi`, which cannot occur
   for `n ≥ 5`.)
6. **No samples.** All three values are 0, and they are left out of JSON (see
   [Reported fields and units](#reported-fields-and-units)).

The code computes these indices in 64-bit floating point. For every sample count up
to 5,000 (a 120 s phase yields at most about 2,400 samples), the floating-point
results equal the exact rational formulas above, so the formulas can be applied
by hand.

**Confidence** (`*_confidence`) is `high` if and only if `n ≥ 10`, the
termination reason is not `max_bytes` **and** no stream failed. Otherwise it is `low`.
(Before version 2.1.0, failed streams did not lower it.)

The flag answers two narrow questions: were there enough intervals for the trimmed
percentile to mean something, and did the run use its full configured window with
all its streams, rather than being cut short by the byte cap or a failure? It does **not** measure variance,
stalls, server load, or agreement with other tools. A run with many stalls can be
`high`. `high` can also accompany `safety_timeout`. Read `*_cv` and the gap between
average and sustained for stalls, and `phases.*.reason` for failed streams.

Throughput values in JSON and JSONL are in bit/s.

**Sustained can still differ from the average.** It trims stalls by design, so on a
link with dips it reports the rate while data is flowing, not the rate over the
phase, and the average and median are reported next to it.

*Version 1.0.0* took the 90th percentile of the band. On a bursty series that lands in
the upper tail: the published four-server check (raw TCP, builds after 0.14.1) found
sustained at 1.2 to 2.8 times the average for upload (median 1.73) and 1.06 to 1.62 for
download (median 1.38), and loopback up to 1.5
([`benchmarks/RESULTS.md`](../benchmarks/RESULTS.md#four-server-check)). *Version 2.0.0*
takes the median. Replaying the same published samples with it
([issue #135](https://github.com/mapleDevJS/netspeed-cli/issues/135#issuecomment-7812986767))
gives 0.86 to 1.54 times the average for real-server upload (median 1.19), 1.03 to 1.35
for download (median 1.23) and at most 1.17 on loopback. That is a replay of old
samples, not a new measurement: one session of about 30 minutes, four servers, no other
times of day. Confidence does not account for variance: that data shows no threshold
that separates a bursty upload from ordinary download variation. Quote the average or
median alongside sustained, and prefer them for raw upload.

### Worked example

A synthetic download has 12 consecutive 50 ms intervals that cover the whole
measurement window (0.6 s), and the phase ends on its configured duration. The
rates in decimal Mbit/s (1 Mbit/s = 10^6 bit/s), in time order and already
sorted, are:

```text
index (sorted):  0   1   2   3   4    5    6    7    8    9   10   11
Mbit/s:          0  20  40  60  80  100  110  120  130  140  150  200
```

Indices for `n = 12`:

| Quantity | Formula | Value |
|---|---|---|
| Median index | `round(0.5 × 11) = round(5.5)` | 6 |
| P90 index | `round(0.9 × 11) = round(9.9)` | 10 |
| `lo` | `ceil(0.3 × 12) = ceil(3.6)` | 4 |
| `hi` | `min(11, floor(0.9 × 12)) = min(11, floor(10.8))` | 10 |
| Retained slice | sorted indices 4 ..= 10, `m = 7` | `[80, 100, 110, 120, 130, 140, 150]` |
| Index within slice | `round(0.5 × 6) = round(3.0)` | 3 |

Results:

| Metric | Calculation | Result |
|---|---|---:|
| Average | Equal intervals covering the window, so the mean of the rates: `1150 ÷ 12` | 95.83 Mbit/s |
| Reported median (P50) | Sorted index 6. The conventional median, `(100 + 110) ÷ 2 = 105`, is **not** what is reported. | 110 Mbit/s |
| Untrimmed P90 | Sorted index 10 | 150 Mbit/s |
| Sustained | Slice index 3 of `[80 … 150]` (sorted index 7) | 120 Mbit/s |
| Peak | `max(200, 95.83)` | 200 Mbit/s |
| Confidence | `n = 12 ≥ 10`, the reason is `duration` and no stream failed | `high` |

The JSON result contains:

```json
"download": 95833333.33333334,
"download_peak": 200000000.0,
"download_median_bps": 110000000.0,
"download_p90_bps": 150000000.0,
"download_sustained_bps": 120000000.0,
"sustained_bps": 120000000.0,
"download_sample_count": 12,
"download_confidence": "high",
"download_termination_reason": "duration"
```

**If the same samples end with `max_bytes`:** every throughput value above is
unchanged, because none of the formulas depend on the reason. Only confidence
changes, to `low`, and `download_termination_reason` becomes `max_bytes`. The low
flag tells the reader that the byte cap ended the window before the configured
duration. The 12 intervals are all there is, and a longer window may have produced
a different sustained value.

This example only checks the arithmetic. The median, P90 and sustained values are
kept in step by the unit test `percentile_metrics_match_the_methodology_worked_example`,
which feeds these samples (as bit/s) through `calculate_percentile_metrics`. The JSON
fields keep the shape that a throwaway test through the 0.14.1 sampler and serializer
produced for version 1.0.0; only the two sustained values changed (140 to 120 Mbit/s). The example establishes nothing about agreement
with any other measurement tool; see [Validation](#validation-benchmark-suite).

## Reported fields and units

Built in [`TestResultBuilder::build`](../src/types.rs).
`download_*` and `upload_*` fields are defined the same way for each direction.

| Field | Unit | Definition and when it is absent |
|---|---|---|
| `ping`, `jitter` | ms | See [Latency](#latency-jitter-and-packet-loss). |
| `packet_loss` | % | Failed HTTP probes, not IP packet loss. |
| `ping_samples` | ms | Successful probe times, in request order. |
| `ping_ci_95` | ms | `[lower, upper]`; absent with fewer than 2 samples. |
| `download`, `download_avg_bps` | bit/s | Average. The two fields are identical. `download` is `null` and `download_avg_bps` is omitted when 0. |
| `download_peak` | bit/s | Peak. `null` when 0. |
| `download_median_bps`, `download_p90_bps`, `download_sustained_bps` | bit/s | See [Sustained throughput](#sustained-throughput). Each is absent when its value is 0 (for example when every sample is 0). |
| `download_samples` | bit/s | Interval rates in time order. `null` when there are none. |
| `download_sample_count`, `download_confidence`, `download_termination_reason` | count, enum, enum | Present when the phase transferred bytes. |
| `download_cv` | ratio 0–1 | Sample standard deviation (`n − 1`) of the samples ÷ their mean. `null` with fewer than 2 samples or a zero mean. |
| `download_ci_95` | **Mbit/s** | Nominal 95% interval for the mean of the samples (Student's t for `n ≤ 30`, otherwise 1.96). It treats consecutive intervals as independent, which they are not, so it understates uncertainty. |
| `latency_download`, `latency_upload` | ms | See [Latency under load](#latency-under-load-and-bufferbloat). `null` when no loaded probe succeeded. |
| `transport` | `http` / `raw_tcp` | Transport actually used. |
| `methodology_version` | semver | Version of this document's definitions. |
| `probe` | object | Present only for `--probe-url` runs: `url`, `version`, `api_version` of the self-hosted Probe that was measured. Omitted otherwise. Adding it did not change any metric definition, so `methodology_version` is unchanged. |
| `sustained_bps`, `median_bps`, `sample_count`, `termination_reason` | | Download-only aliases of the corresponding `download_*` field. There are no upload aliases. |
| `download_grade`, `upload_grade`, `overall_grade`, `connection_rating` | | Interpretations; see [Grades and ratings](#grades-and-ratings). |

"Absent" means the key is omitted from JSON; the average, peak, samples and
latency fields instead serialize as `null`. A skipped phase (`--no-download`,
`--no-upload`) leaves its fields absent or `null` and is recorded in `phases`.

**CSV** ([`write_csv`](../src/formatter/mod.rs))
has one row with server, timestamp, distance, ping, jitter, packet loss, the
**average** download and upload and their peaks (bit/s), the client IP, and
`methodology_version`. It writes `0` for a missing measurement. It has no sustained,
median, transport, sample count, confidence or termination reason, so a CSV row is
not enough to judge comparability.

**Display headline.** The card report (`dashboard`, the default) and the `detailed`
report headline the **sustained** value and fall back to the average when a phase has no sustained value. In 0.14.1, `--format
dashboard` headlined the **average**. **Since 0.15.0:** the dashboard headlines
sustained like the default, and prints a note with the average when a raw TCP
upload's sustained value is at least 1.3 times its average. These are display
changes only: no metric, JSON field, grade or confidence changes. In the card report
the grade on a card still comes from the average (see
[Grades and ratings](#grades-and-ratings)), not from the headline next to it.

## Latency under load and bufferbloat

- **Load**: the download and upload transfers themselves. There is no separate
  load generator.
- **Sampling** ([`measure_latency_under_load`](../src/servers.rs)):
  the monitor runs alongside the whole transfer task, including its warm-up (and,
  for raw TCP, connection setup). It uses the same HTTP probe as idle latency and
  the same success rule. It waits 100 ms after each attempt before the next one.
  Each direction's result, `latency_download` or `latency_upload`, is the
  arithmetic mean of its successful probes. It is absent if there were none.
- **Bufferbloat (added latency)**: `max(0, latency_under_load − idle ping)` in
  milliseconds, computed per direction.
- **Caveat**: loaded latency shares the transfer's path and the client's CPU and
  event loop. On very fast links the client can add its own scheduling delay to
  these samples.

Bufferbloat grade thresholds, used in the [plain-sentence summary](#plain-sentence-summary) (added milliseconds):

| Added latency | Grade |
|---|---|
| < 3 | A+ |
| < 5 | A |
| < 10 | A- |
| < 20 | B+ |
| < 30 | B |
| < 50 | C |
| < 100 | D |
| >= 100 | F |

The `detailed` report uses a coarser five-band variant: A under 5 ms, B under 20 ms, C
under 50 ms, D under 100 ms, otherwise F. Both are heuristics.

## Grades and ratings

All grades below are **interpretations** (see [Scope and status](#scope-and-status)).
Throughput grades are computed from `download` / `upload` (the phase **average**),
**not** from the sustained value
([`result_processor.rs`](../src/result_processor.rs)).
Those fields hold bit/s, like `download_avg_bps` and `upload_avg_bps`; the grader
divides by 1,000,000 and compares **Mbit/s** with the thresholds below. For example,
a JSON `download` of `100000000` (bit/s) is 100 Mbit/s when it is graded.
The same run can therefore show a sustained headline above the speed its grade
reflects. Changing the grade input would be a major methodology change.

### Profiles

`--profile` selects the thresholds and weights. The default is `power-user`.

| Profile | "Excellent" download (Mbit/s) | "Excellent" upload (Mbit/s) | "Excellent" ping (ms) | "Excellent" jitter (ms) | Weights: ping / jitter / download / upload |
|---|---|---|---|---|---|
| `power-user` | 500 | 250 | 10 | 2 | 0.25 / 0.20 / 0.30 / 0.25 |
| `gamer` | 100 | 50 | 5 | 1 | 0.40 / 0.30 / 0.15 / 0.15 |
| `streamer` | 200 | 100 | 30 | 5 | 0.15 / 0.15 / 0.55 / 0.15 |
| `remote-worker` | 100 | 50 | 20 | 3 | 0.20 / 0.15 / 0.25 / 0.40 |
| `casual` | 50 | 25 | 30 | 5 | 0.25 / 0.15 / 0.35 / 0.25 |

The upload threshold is always 50% of the download threshold.

### Per-metric letter grades

Let `E` be the profile's "excellent" value from the table. See
[`grades.rs`](../src/grades.rs).

**Ping** (lower is better): A+ at <= 0.5E; A at <= E; A- at <= 1.5E; B at <= 3E;
C at <= 4.5E; D at <= 6E; otherwise F.

**Jitter** (lower is better): A+ at <= 0.5E; A at <= E; B at <= 2E; C at <= 3E;
D at <= 8E; otherwise F.

**Download / upload** (higher is better, with `E` the download or upload value
from the table): A+ at >= 2E; A at >= E; B at >= 0.75E; C at >= 0.4E; D at >= 0.15E;
otherwise F.

**Stability** (coefficient of variation, as a percentage): A+ under 3, A under 5,
B under 8, C under 15, D under 25, otherwise F. The plain-sentence summary grades
`*_cv × 100` (sample standard deviation).

### Plain-sentence summary

Below the overall grade, human-readable reports say what the result means, for example "Fast and
steady. Latency rises during uploads, so calls may lag while files upload." Fixed rules choose the
words from the values measured in that run and the active profile
([`verdict.rs`](../src/formatter/verdict.rs)). The same result and profile always give the same
words. JSON, JSONL and CSV do not include them.

Each per-metric grade above falls in one of three levels: **good** (A+ to B), **fair** (B- to C-)
or **poor** (D and F). Skipped phases are ignored.

**Speed** is "fast", "moderately fast" or "slow" for a good, fair or poor download or upload grade.
If the two differ, both are named. If only one was measured, only that one is named. In both cases
steadiness comes first, as in "Steady, with fast downloads."

**Steadiness.** The result is "unsteady" if any latency probe failed, jitter is not good, or the
variation of either transfer is poor. It is "steady" if none of these holds and jitter was
measured. Otherwise nothing is said.

**Consequence.** At most one is added, the first that applies:

1. Some latency probes failed.
2. Latency under load is not good in either direction (30 ms or more added).
3. Idle latency is not good.
4. Jitter is not good.
5. Download speed is poor.
6. Upload speed is poor.
7. Throughput variation is poor.

The activity named depends on the profile. The wording says what may happen. It does not give a
cause or promise performance.

If neither download nor upload was measured, the report says that too little was measured. If
latency and jitter are also missing, nothing is printed.

### Overall grade

Each present metric is converted to a score and combined with the profile weights
([`grade_overall`](../src/grades.rs)).
Missing metrics are left out and the remaining weights are renormalized.

| Grade | Score | | Grade | Score |
|---|---|---|---|---|
| A+ | 100 | | C+ | 70 |
| A | 95 | | C | 65 |
| A- | 90 | | C- | 60 |
| B+ | 85 | | D | 50 |
| B | 80 | | F | 25 |
| B- | 75 | | | |

The weighted average score maps back to a letter: A+ >= 97; A >= 93; A- >= 90;
B+ >= 87; B >= 80; B- >= 77; C+ >= 70; C >= 65; C- >= 60; D >= 50; otherwise F.
With no measurements the overall grade is absent.

### Connection rating

`connection_rating` (Excellent, Great, Good, Fair, Moderate, Poor, Unknown) is a
profile-independent summary. Ping is scored 100/80/60/40/20 at under 10/30/60/100 ms
and above. Jitter uses the same scores at under 2/5/10/20 ms. Download and upload
(averages) score 100/85/70/55/40/25/10 at or above 500/200/100/50/25/10 Mbit/s and
below. The mean score of the present metrics maps to a rating at 90/75/55/40/25.
Unknown means no metric was present.

## Comparing runs

A shared `methodology_version` tells you that both results were computed with the
same **formulas**: the same percentile and trimming rule, the same latency
statistic and the same grade inputs. It does not say that the runs measured
the same thing. Two runs are reasonably comparable only when these also match or
are recorded:

| Condition | Where to find it |
|---|---|
| Crate version | `version` (JSON) |
| Server | `server.id`, `server.name`, `server.distance` |
| Transport actually used | `transport` (with `--protocol auto` it can differ between runs) |
| Stream count | not in the result: record whether `--single` was used |
| Termination policy | not in the result: record `--duration` or `--unlimited-bytes` |
| How each phase ended | `*_termination_reason`, `*_confidence`, `*_sample_count`, `phases` |
| Grade profile (for grades only) | not in the result: record `--profile` |
| Time and client network | `timestamp`, `client_ip`; Wi-Fi, VPN and competing traffic are not recorded |

Transfer details that are not metric definitions can change between crate
versions without a methodology bump. Examples are the server list and selection
in 0.14.1, and the size of raw protocol commands (see
[Changes shipped in 0.15.0](#changes-shipped-in-0150)). Raw TCP results from before
and after that change are not like-for-like: single-stream raw upload against the
bundled loopback server rose from 43.4% to 75.6% of `iperf3`. Compare the crate
version, and for an unreleased build the commit, as well as `methodology_version`.

The fields not in the result make JSON from the default and fixed-duration modes
look alike. CSV has fewer fields still; see [Reported fields and units](#reported-fields-and-units).
Results stored without `methodology_version` load with `1.0.0` (see
[Versioning](#versioning-and-stability-commitment)), which does not establish how
they were produced. **Do not compare `sustained` across a 1.x and a 2.x result**: the
same samples give a lower value under 2.0.0: about 30 % lower for a typical
real-server raw upload and about 10 % lower for download (replayed published data).
The average, median, P90 and peak are unchanged.

## Known limitations

- **Byte cap.** At measured rates above roughly 430 Mbit/s, the default cap
  ends the phase before 5 s (`max_bytes`, `low` confidence). A fixed duration
  gives the test a longer window and can increase traffic.
- **Raw TCP connection setup inside the window (0.14.1).** See the measurement-clock
  row in [Download and upload](#download-and-upload). In 0.14.1 it lowers the raw TCP
  average and can add zero-rate samples, most visibly on short or high-latency runs.
  Fixed in 0.15.0.
- **Inferred termination reason.** `duration` does not prove the full window
  elapsed; see [Termination](#termination).
- **HTTP overhead.** The default transport is HTTP with per-request overhead.
  It measures goodput of that protocol, which can read lower than raw TCP on fast
  links. `--protocol raw` avoids HTTP framing but depends on the server exposing the
  socket protocol.
- **Client-side counting.** Upload bytes are counted when the client hands them to
  the HTTP stack or writes them to the socket, not when the server receives them.
- **Client limits.** CPU, TLS cost, and the OS network stack can bottleneck a
  multi-gigabit run before the link does. The benchmark harness provides a way to
  check this against `iperf3`.
- **Single vantage point.** One client, one server, one moment. Results vary with
  server choice, time of day, Wi-Fi, VPNs and competing traffic. They say nothing
  about other destinations.
- **Probe results (`--probe-url`).** A result measured against a self-hosted Netspeed Probe
  describes the path to that Probe only. Latency, throughput, grades and the connection
  rating are computed exactly as for any server; they do not describe your internet
  connection, and loopback or LAN values should not be compared with speedtest.net results.
  Human output labels them accordingly: the header reads "PATH RATING" instead of "NETSPEED",
  the rating line reads "Path rating:" instead of "Overall:", and the plain-sentence
  summary starts with "Path to this Probe:". JSON field names, types and values
  (`overall_grade`, `download_grade`, `upload_grade`, `connection_rating`) are unchanged; the
  `probe` object marks these runs.
- **Third-party servers.** Release 0.14.1 uses the Speedtest.net JSON feed
  with up to 85 entries. Automatic selection uses a distance-based shortlist
  when location is available, then measures response time among reachable
  candidates. Server capacity and load remain external variables.
- **Latency is HTTP latency**, packet loss is HTTP probe failure, and sampling is
  small (8 probes), so both are coarse.
- **Heuristic grades.** Thresholds are opinionated, were not derived from a
  standard, and use the average rather than the sustained throughput.
- **Validation.** Published benchmarks cover one macOS host and compare against
  `iperf3` only; see [Validation](#validation-benchmark-suite).

## Differences from Ookla Speedtest

netspeed-cli talks to speedtest.net servers but is an independent implementation.
We make no claim that its numbers equal the official Speedtest apps or CLI. Known
differences:

| Area | netspeed-cli | Ookla Speedtest |
|---|---|---|
| Transport | HTTP by default; raw TCP socket protocol opt-in | Proprietary client protocol (multi-connection TCP, with their own measurement logic) |
| Headline value | Median within the bounded sample slice described above | Ookla's public guide describes adapting the transfers and number of connections during measurement |
| Latency | Mean time to response headers across successful HTTP probes, from eight attempts | Ookla's public TCP method describes repeated round trips and reports the lowest value |

See [Ookla's public measurement guide](https://ooklaserver.org/help/guides/how-does-speedtest-measure-my-network-speeds)
for its description of the Speedtest service. Any statement that netspeed-cli
matches Ookla would need a published, reproducible benchmark in this repository.
The only published benchmark compares against `iperf3`, not Ookla.

## Validation: benchmark suite

The [benchmark harness](../benchmarks/README.md) can compare raw TCP or HTTP
with `iperf3` on a controlled link. Run default HTTP separately from raw TCP
with a fixed duration to measure the effect of the test settings. The results
template requires raw data, the environment, and observed limitations. The
harness README documents the conditions for the optional Ookla script.

**Status.** At the `v0.14.1` tag, [`benchmarks/RESULTS.md`](../benchmarks/RESULTS.md)
reported **no published run**: nothing about 0.14.1 had been validated against
`iperf3` or any other tool. Since then, results have been published for one macOS
host: a loopback comparison with `iperf3` (raw data in
[`benchmarks/published/`](../benchmarks/published/20261216T034937Z/)) and before/after
checks against four speedtest.net servers. They are labelled `netspeed-cli 0.14.1`,
but only the first two loopback runs (commits `5020e88` and `23c190d`) used source
identical to the tag. Later runs used development commits with raw transfer changes that shipped in 0.15.0.

What those results do and do not show:

- On loopback, one stream each, the sustained value read **below** `iperf3`: 82.5%
  (download) and 75.6% (upload, after the raw-upload change; 43.4% before it). They
  do **not** show that the sustained definition matches `iperf3`. They show the
  measurement is repeatable (spread 0.1% to 2.5%) and document a gap whose cause has
  not been established.
- Four-stream ratios above 100% reflect `iperf3 -P 4` degrading on that host and are not
  evidence of higher accuracy.
- Real-server runs validate nothing about accuracy: no reference tool ran on the
  same path.
- An earlier run compared different stream counts and is kept, labelled, in the same
  file.

A synthetic example such as the [worked example](#worked-example) verifies only
that the reported values follow from the samples. Agreement with another tool can
only be established by published runs on a stated link.

## Versioning and stability commitment

`methodology_version` follows semantic versioning and is independent of the crate
version.

- **Major**: a metric definition or its computation changed in a way that makes
  results from different versions non-comparable. Examples: a different sustained
  percentile or trimming rule, a different latency statistic, grading from the
  sustained value instead of the average, a different grade threshold.
- **Minor**: a metric or reported field was added without changing existing
  definitions.
- **Patch**: documentation clarifications published as a new methodology revision.
  Errata can also describe the behavior of an already released version while
  retaining the identifier emitted by that version.

Commitments:

1. Breaking changes to metric definitions trigger a **major** bump.
2. Every methodology change, of any size, is announced in `CHANGELOG.md` and
   recorded in the history below, in the same change that alters the behavior.
3. In 0.14.1, results missing a recorded version deserialize with the built-in
   version `1.0.0`. A missing field does not establish the original version
   or the settings under which that result was recorded.

## Changes shipped in 0.15.0

These changes shipped in [0.15.0](https://github.com/mapleDevJS/netspeed-cli/releases/tag/v0.15.0), not 0.14.1. None changes a metric
definition, a reported field, a grade input or the confidence rule, so the
methodology version is unchanged. They do change measured values on raw TCP, so
results are not like-for-like across them.

| Change | Effect |
|---|---|
| Raw upload: 512 KiB first command, then 4 MiB per command | Fewer idle round trips on fast links. Loopback single-stream upload 47.8 to 83.2 Gbit/s; one real server 449.7 to 1,038.6 Mbit/s average with default streams. HTTP is unaffected. |
| Raw download: 4 MiB per `DOWNLOAD` command (was 1 MiB) | Single-stream real-server download rose 39% to 78% on four servers, default streams 6% to 21%. Upload is unaffected. |
| Raw TCP connects and handshakes before the measurement clock and deadline start | Connection setup no longer counts in the raw TCP average, and a slow handshake can no longer use up the phase deadline. Raises raw TCP averages, most on short or high-latency runs: with a synthetic 150 ms and 400 ms handshake delay and 5 s phases, the old window lost about 4% and 9% and the new one under 1% ([results](../benchmarks/RESULTS.md#raw-tcp-connect-outside-the-measurement-window)). Not measured on real servers. HTTP is unaffected. |
| `--format dashboard` headlines sustained; bursty-upload note | Display only (see [Reported fields and units](#reported-fields-and-units)). |

Evidence and limits are in [`benchmarks/RESULTS.md`](../benchmarks/RESULTS.md).

## Version history

| Version | Crate | Change |
|---|---|---|
| 1.0.0 | 0.14.0 | First versioned statement of the existing definitions and first release to emit `methodology_version`. |
| 2.0.0 | 0.16.0 | Sustained is the median of the trimmed band, not its 90th percentile ([#135](https://github.com/mapleDevJS/netspeed-cli/issues/135)). Average, median, untrimmed P90, peak, confidence, grades and every field name are unchanged. |
| 2.1.0 | The release after 0.19.0 | A phase with a failed stream has `low` confidence, over HTTP and raw TCP ([#356](https://github.com/mapleDevJS/netspeed-cli/issues/356)). How speeds, latency and grades are calculated is unchanged, so they stay comparable with 2.0.0. This is why the version is minor although the definition of `*_confidence` changed. |

The raw TCP command-size changes listed above leave the version at 1.0.0 because they
are transfer details, not definitions; see [Comparing runs](#comparing-runs).

Documentation errata for 0.14.1 (no change to measurement behavior or to the
emitted version): HTTP probe timing and success rule; the meaning of `packet_loss`;
the measurement clock, sampling intervals, final-interval rule, byte counting
and HTTP upload payload adaptation; how the termination reason is inferred;
percentile indices, the even-count median, and the trimming slice; peak
calculation; the meaning of the confidence flag; field units, aliases, missing
values and CSV contents; the two stability calculations; comparability; and the
0.14.1 benchmark status.
