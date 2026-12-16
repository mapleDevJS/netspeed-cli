# netspeed-cli measurement methodology

**Measurement methodology version: 1.0.0.** Introduced in crate 0.14.0.
This reference describes the implementation in crate 0.14.1.

JSON, JSONL, and CSV results carry `methodology_version`. Human-readable
reports show the version in the footer. `netspeed-cli --methodology` prints
the version and a link to the default branch. For a released binary, use the
documentation at its crate release tag. The version constant lives in
[`src/methodology.rs`](../src/methodology.rs).

A matching major version means existing metric definitions are intended to
be compatible. When comparing runs, also record the crate version, server,
actual transport, stream count, and phase limits. The server discovery update
in 0.14.1, for example, can change the path measured without changing a formula.

## Contents

1. [Scope and status](#scope-and-status)
2. [Latency, jitter and packet loss](#latency-jitter-and-packet-loss)
3. [Download and upload](#download-and-upload)
4. [Sustained throughput](#sustained-throughput)
   - [Worked example](#worked-example)
5. [Latency under load and bufferbloat](#latency-under-load-and-bufferbloat)
6. [Grades and ratings](#grades-and-ratings)
7. [Known limitations](#known-limitations)
8. [Differences from Ookla Speedtest](#differences-from-ookla-speedtest)
9. [Validation: benchmark suite](#validation-benchmark-suite)
10. [Versioning and stability commitment](#versioning-and-stability-commitment)
11. [Version history](#version-history)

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

| Item | Definition |
|---|---|
| What is measured | Elapsed time from starting an HTTP `GET` for `latency.txt` until the response headers are available. The probe checks the status and leaves the response body unread. Idle and loaded latency use HTTP even when transfers use raw TCP. |
| Samples | 8 sequential requests (`ping_attempts`), no concurrency. |
| Warm-up | None. The first request may include connection setup (DNS, TCP, TLS), so it can read higher than the rest. |
| Headline `ping` | **Arithmetic mean** of successful samples, in milliseconds. Not the median or minimum. Successful sample times, in request order, are exposed as `ping_samples`. |
| `ping_ci_95` | Nominal two-sided 95% confidence interval for the mean of successful samples. Uses the sample standard deviation and Student’s t when 2–30 samples are available. Omitted with fewer than two successful samples. |
| Jitter | Mean absolute difference between **consecutive successful** samples: `sum(abs(x[i+1] - x[i])) / (n - 1)`. Zero when fewer than two samples succeed. |
| Packet loss | `(8 - successful requests) / 8 * 100`. This is the share of HTTP requests that failed or returned a non-success status. TCP can recover lost packets without a failed probe. Each failed probe contributes 12.5 percentage points. |

If every request fails, the run stops with an error: there is no ping result.

HTTP probe time includes server processing and any connection setup incurred
by that request. See [the probe implementation](../src/servers.rs#L443).

## Download and upload

Each transfer phase has a warm-up followed by a measurement window.

| Item | Definition |
|---|---|
| Transport | `transport` is `http` (default) or `raw_tcp`. `--protocol raw` uses the speedtest.net socket protocol (`HI`, `DOWNLOAD <n>`, `UPLOAD <n> 0`) on the server URL's port, which defaults to 8080. `--protocol auto` tries raw first and falls back to HTTP with a warning. The `transport` field records what was actually used. |
| Streams | 4 concurrent streams by default; 1 with `--single`. |
| Warm-up | Up to 1 second and 16 MiB in total (split across streams). Warm-up bytes are never counted and never produce samples. |
| Sampling | The sampler targets 50 ms intervals and divides the bytes added across all streams by the actual elapsed time since the preceding sample. Zero-throughput samples are retained. A final interval shorter than 50 ms is sampled only if the phase would otherwise have no samples. |
| Average (`download`, `upload`, `*_avg_bps`) | Measured bytes × 8 divided by the bandwidth loop's elapsed seconds, in bit/s. |
| Peak (`*_peak`) | The larger of the phase average and the highest sampled interval rate. The loop tracks the interval peak in whole bit/s. |
| HTTP download | Streams `random*.jpg` responses; bytes are counted as response chunks arrive. |
| HTTP upload | `POST` to `upload.php` with payloads that grow from 200 KB to 2 MB to reduce request overhead; bytes are counted as the request body is consumed by the transport (not when the server acknowledges). At least one request must complete. |
| Raw upload | `UPLOAD` commands with payloads of up to 512 KiB. |

See [the sampling and total-rate calculation](../src/bandwidth_loop.rs#L86)
and [the transfer policies](../src/transport.rs).

### Termination

A completed phase reports `download_termination_reason` or
`upload_termination_reason`. The policy evaluates the byte cap first,
allowing for its split across streams, followed by the safety threshold and
the configured duration.

| Reason | Meaning |
|---|---|
| `max_bytes` | The byte cap was reached. **Default policy:** 256 MiB of measured bytes across all streams (including `--single`) or a 5 second window, whichever comes first. |
| `duration` | The configured measurement window is the reported reason when neither the byte cap nor the safety threshold wins. The default window is 5 seconds. Explicit duration is capped at 120 seconds. |
| `safety_timeout` | The bandwidth loop's elapsed time reached the policy's safety threshold (30 seconds for the default byte-capped policy, 120 seconds for duration or unlimited policies). This describes the completed loop. Setup and warm-up add time to the overall run. |

A transfer that averages about 430 Mbit/s consumes 256 MiB in five seconds.
At higher measured rates the cap can shorten the window and produces a
`low` confidence flag. To collect a longer sample, set a fixed duration such
as `--duration 30s`. This removes the byte cap and can use substantially more
traffic. Raw TCP is an option when the selected server supports it.

## Sustained throughput

Sustained throughput describes the upper portion of a bounded slice of
sorted throughput samples. Read it alongside the average and median to
recognize runs with stalls or wide variation.

1. Sort the measurement samples in ascending order. Warm-up transfers
   contribute no bytes or samples to the measurement.
2. For a sorted slice of length `m`, the percentile at fraction `p` is the
   element at zero-based index `round(p × (m − 1))`. Halfway cases round up.
   Use the full sample set at `p = 0.5` for the reported median and
   `p = 0.9` for the untrimmed P90.
3. For `n ≥ 5` samples, take the **inclusive** slice between indices
   `lo = ceil(0.30 × n)` and `hi = min(n − 1, floor(0.90 × n))`.
   Apply the same percentile calculation at `p = 0.9` within the slice.
   If there are fewer than five samples or `lo ≥ hi`, use the reported median.
4. Confidence is `high` if there are at least ten samples and the phase reason
   differs from `max_bytes`. Otherwise it is `low`. This flag describes
   sample count and byte-cap status. A `high` flag can also accompany
   `safety_timeout`.

Throughput in JSON and JSONL is expressed in bit/s. The fields `sustained_bps`,
`median_bps`, `sample_count`, and `termination_reason` are download aliases.
See [the percentile and confidence implementation](../src/task_runner.rs#L331).

### Worked example

A synthetic download ends on its configured duration. Its 12 consecutive
50 ms samples cover the entire measurement window. Listed in ascending order,
their rates in Mbit/s are:

```text
0, 20, 40, 60, 80, 100, 110, 120, 130, 140, 150, 200
```

| Metric | Calculation | Result |
|---|---|---:|
| Average | The intervals are equally long, so `1150 ÷ 12` | 95.83 Mbit/s |
| Reported median / P50 | Full set index `round(0.5 × 11) = 6` | 110 Mbit/s |
| Untrimmed P90 | Full set index `round(0.9 × 11) = 10` | 150 Mbit/s |
| Sustained | Full-set indices 4–10 give `[80, 100, 110, 120, 130, 140, 150]`. Slice index `round(0.9 × 6) = 5` | 140 Mbit/s |
| Peak | Larger of the highest sampled rate and the phase average | 200 Mbit/s |
| Confidence | Twelve samples and `termination_reason = duration` | `high` |

The JSON result contains `140000000` in `download_sustained_bps`. With
the same samples and a `max_bytes` ending, the sustained value is the same
and confidence becomes `low`.

## Latency under load and bufferbloat

- **Load**: the download and upload transfers themselves. There is no separate
  load generator.
- **Sampling**: the monitor runs alongside the transfer task, including its
  setup and warm-up. It uses the same HTTP probe as idle latency and waits
  100 ms after each attempt before issuing another. Each direction's result,
  `latency_download` or `latency_upload`, is the arithmetic mean of its
  successful probes. It is absent if there were none.
- **Bufferbloat (added latency)**: `max(0, latency_under_load - idle ping)` in
  milliseconds, computed per direction.
- **Caveat**: loaded latency shares the transfer's path and the client's CPU and
  event loop. On very fast links the client can add its own scheduling delay to
  these samples.

Bufferbloat grade thresholds, used in the interpretation text (added milliseconds):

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

The dashboard uses a coarser five-band variant: A under 5 ms, B under 20 ms, C
under 50 ms, D under 100 ms, otherwise F. Both are heuristics.

## Grades and ratings

All grades below are **interpretations** (see [Scope and status](#scope-and-status)).
Throughput grades are computed from `download` / `upload` (the average, in Mbit/s),
**not** from the sustained value. This is current behavior and is documented here so
it is not a surprise; changing it would be a major methodology change.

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

Let `E` be the profile's "excellent" value from the table.

**Ping** (lower is better): A+ at <= 0.5E; A at <= E; A- at <= 1.5E; B at <= 3E;
C at <= 4.5E; D at <= 6E; otherwise F.

**Jitter** (lower is better): A+ at <= 0.5E; A at <= E; B at <= 2E; C at <= 3E;
D at <= 8E; otherwise F.

**Download / upload** (higher is better, with `E` the download or upload value
from the table): A+ at >= 2E; A at >= E; B at >= 0.75E; C at >= 0.4E; D at >= 0.15E;
otherwise F.

**Stability** (sample standard deviation divided by mean, expressed as a percentage): A+ under 3;
A under 5, B under 8, C under 15, D under 25, and F otherwise. Stability is
unavailable with fewer than two samples or a zero mean.

### Overall grade

Each present metric is converted to a score and combined with the profile weights.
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
With no measurements the overall grade is F.

### Connection rating

`connection_rating` (Excellent, Great, Good, Fair, Moderate, Poor, Unknown) is a
profile-independent summary. Ping is scored 100/80/60/40/20 at under 10/30/60/100 ms,
jitter at under 2/5/10/20 ms, and download and upload on a 100/85/70/55/40/25/10
scale at 500/200/100/50/25/10 Mbit/s. The mean score maps to a rating at 90/75/55/40/25.

## Known limitations

- **Byte cap.** At measured rates above roughly 430 Mbit/s, the default cap
  can become the limiting factor. A fixed duration gives the test a longer
  window and can increase traffic.
- **HTTP overhead.** The default transport is HTTP/TLS with per-request overhead.
  It measures goodput of that protocol, which can read lower than raw TCP on fast
  links. `--protocol raw` avoids HTTP framing but depends on the server exposing the
  socket protocol.
- **Client limits.** CPU, TLS cost, and the OS network stack can bottleneck a
  multi-gigabit run before the link does. The benchmark harness provides a way to check this against `iperf3`.
- **Single vantage point.** One client, one server, one moment. Results vary with
  server choice, time of day, Wi-Fi, VPNs and competing traffic. They say nothing
  about other destinations.
- **Third-party servers.** Release 0.14.1 uses the Speedtest.net JSON feed
  with up to 85 entries. Automatic selection uses a distance-based shortlist
  when location is available, then measures response time among reachable
  candidates. Server capacity and load remain external variables.
- **Latency is HTTP latency**, packet loss is HTTP request failure, and sampling is
  small (8 samples), so both are coarse.
- **Heuristic grades.** Thresholds are opinionated, were not derived from a
  standard, and use the average rather than the sustained throughput.
- **Validation.** See the benchmark results for the scope and status of
  empirical comparisons.

## Differences from Ookla Speedtest

netspeed-cli talks to speedtest.net servers but is an independent implementation.
We make no claim that its numbers equal the official Speedtest apps or CLI. Known
differences:

| Area | netspeed-cli | Ookla Speedtest |
|---|---|---|
| Transport | HTTP/TLS by default; raw TCP socket protocol opt-in | Proprietary client protocol (multi-connection TCP, with their own measurement logic) |
| Headline value | P90 within the bounded sample slice described above | Ookla's public guide describes adapting the transfers and number of connections during measurement |
| Latency | Mean time to response headers across successful HTTP probes, from eight attempts | Ookla's public TCP method describes repeated round trips and reports the lowest value |

See [Ookla's public measurement guide](https://ooklaserver.org/help/guides/how-does-speedtest-measure-my-network-speeds)
for its description of the Speedtest service.

## Validation: benchmark suite

The [benchmark harness](../benchmarks/README.md) can compare raw TCP or HTTP
with `iperf3` on a controlled link. Run default HTTP separately from raw TCP
with a fixed duration to measure the effect of the test settings. The results
template requires raw data, the environment, and observed limitations. The
harness README documents the conditions for the optional Ookla script.

See [benchmark results](../benchmarks/RESULTS.md) for the publication status
and any observed agreement with the `iperf3` receiver-side baseline.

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

## Version history

| Version | Crate | Change |
|---|---|---|
| 1.0.0 | 0.14.0 | First versioned statement of the existing definitions and first release to emit `methodology_version`. |

Documentation errata for 0.14.1 clarify percentile indices, probe timing, peak
calculation, and the meaning of the confidence flag. Measurement behavior
and the emitted version remain the same.
