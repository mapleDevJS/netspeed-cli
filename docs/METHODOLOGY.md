# netspeed-cli measurement methodology

**Methodology version: 1.0.0** (first documented in the release after 0.13.0; it describes the behavior of 0.13.0)

Every machine-readable result carries this version as `methodology_version`
(JSON, JSONL, CSV). Human-readable reports show it in the footer, and
`netspeed-cli --methodology` prints it. A result is only comparable with another
result if both were produced under the same **major** methodology version.

This document describes what the code does, not what we would like it to do. Where
netspeed-cli differs from other tools, or where a number is weaker than it looks,
that is stated here. The source of truth for the version is `METHODOLOGY_VERSION`
in `src/methodology.rs`.

## Contents

1. [Scope and status](#scope-and-status)
2. [Latency, jitter and packet loss](#latency-jitter-and-packet-loss)
3. [Download and upload](#download-and-upload)
4. [Sustained throughput](#sustained-throughput)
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
| What is measured | Time for one complete HTTP `GET` of the server's `latency.txt`. Not ICMP and not a bare TCP handshake. |
| Samples | 8 sequential requests (`ping_attempts`), no concurrency. |
| Warm-up | None. The first request may include connection setup (DNS, TCP, TLS), so it can read higher than the rest. |
| Headline `ping` | **Arithmetic mean** of successful samples, in milliseconds. Not the median or minimum. All samples are available as `ping_samples`. |
| `ping_ci_95` | 95% confidence interval of the mean, reported when at least two samples exist. |
| Jitter | Mean absolute difference between **consecutive successful** samples: `sum(|x[i+1] - x[i]|) / (n - 1)`. Zero when fewer than two samples succeed. |
| Packet loss | `(8 - successful requests) / 8 * 100`. This is the share of HTTP requests that failed or returned a non-success status. It is **not** ICMP packet loss, and a lossy link that TCP retransmits will show up as added latency, not as loss. With 8 samples the resolution is 12.5%. |

If every request fails, the run stops with an error: there is no ping result.

Because latency is an HTTP round trip, it includes server processing time and TLS
overhead, and is typically a little higher than an ICMP ping to the same host.

## Download and upload

Each transfer phase has a warm-up followed by a measurement window.

| Item | Definition |
|---|---|
| Transport | `transport` is `http` (default) or `raw_tcp`. `--protocol raw` uses the speedtest.net socket protocol (`HI`, `DOWNLOAD <n>`, `UPLOAD <n> 0`) on the server URL's port, which defaults to 8080. `--protocol auto` tries raw first and falls back to HTTP with a warning. The `transport` field records what was actually used. |
| Streams | 4 concurrent streams by default; 1 with `--single`. |
| Warm-up | Up to 1 second and 16 MiB in total (split across streams). Warm-up bytes are never counted and never produce samples. |
| Sampling | Throughput is sampled every 50 ms during the measurement window, from bytes transferred in each interval, summed over all streams. Zero-throughput intervals (stalls) are kept. |
| Average (`download`, `upload`, `*_avg_bps`) | Total measured bytes divided by measured wall time. Kept for compatibility: older versions headlined this value. |
| Peak (`*_peak`) | The highest single 50 ms interval. Short bursts can make this much larger than the sustained value. |
| HTTP download | Streams `random*.jpg` responses; bytes are counted as response chunks arrive. |
| HTTP upload | `POST` to `upload.php` with payloads that grow from 200 KB to 2 MB to reduce request overhead; bytes are counted as the request body is consumed by the transport (not when the server acknowledges). At least one request must complete. |
| Raw upload | `UPLOAD` commands: the first on each stream carries 512 KiB, later ones 4 MiB (each waits for the server's `OK`). Bytes are counted as they are written, in 64 KiB slices. |

### Termination

A phase ends for exactly one reason, reported as `termination_reason`
(`download_termination_reason` / `upload_termination_reason` per direction):

| Reason | Meaning |
|---|---|
| `max_bytes` | The byte cap was reached. **Default policy:** 256 MiB of measured bytes across all streams (including `--single`) or a 5 second window, whichever comes first. |
| `duration` | The configured wall-clock window elapsed (`--duration`, or the default 5 second window). |
| `safety_timeout` | The hard ceiling elapsed: 120 seconds with `--unlimited-bytes` or `--duration` (a `--duration` above 120 seconds is capped to 120). The default byte-capped policy has a 30 second ceiling. |

On fast links the 256 MiB cap ends the phase early: 256 MiB in 5 seconds is about
430 Mbit/s, so links faster than that finish on `max_bytes` with fewer samples and
**low confidence** (see below). Use `--duration 30s` or `--unlimited-bytes` for
fast links, preferably with `--protocol raw`.

## Sustained throughput

The headline throughput in reports and in `*_sustained_bps` is a trimmed
percentile of the 50 ms interval samples:

1. Warm-up is excluded; only measurement-window samples are used.
2. Samples are sorted ascending.
3. The **bottom 30%** is discarded (slow start, congestion dips, stalls) and the
   **top 10%** is discarded (bursts, buffer and burst-credit spikes).
4. The **90th percentile** of the remaining middle band is the sustained value.
   Percentile positions use nearest-rank on the sorted samples.

Fallbacks and companions:

- With **fewer than 5 samples**, trimming is not meaningful and sustained falls back
  to the **median**.
- The median (`*_median_bps`, 50th percentile) and the untrimmed P90
  (`*_p90_bps`) are reported next to it, with `*_sample_count`.
- **Confidence** (`*_confidence`) is `high` only when there are at least 10 samples
  **and** the phase did not end on `max_bytes`. Otherwise it is `low`. A capped
  phase is therefore explicitly low-confidence: the cap limited the evidence.
- The bare names `sustained_bps`, `median_bps` and `sample_count`, and
  `termination_reason`, are aliases for the download direction.

Because the bottom 30% is dropped and a high percentile is taken, sustained
throughput reads **higher than the plain average** on a link with dips. That is the
intent (sustained capacity rather than the worst moments), but it is a choice, and
it is why the average and the median are always reported next to it.

On a real link the gap can be large. Across four speedtest.net servers, raw TCP upload
read 1.2 to 2.8 times its average as sustained and download 1.06 to 1.64 (loopback: 1.01);
see [`benchmarks/RESULTS.md`](../benchmarks/RESULTS.md#four-server-check). The rich
dashboard prints a note, with the average, when a raw upload's sustained value is at
least 1.3 times its average, which on real servers is most of the time. This changes the
display only; no metric, JSON field, grade or confidence changes. Confidence does not
account for variance: the same data shows no threshold that separates a bursty upload
from ordinary download variation.

## Latency under load and bufferbloat

- **Load**: the download and upload transfers themselves. There is no separate
  load generator.
- **Sampling**: while each transfer runs, the same `latency.txt` request used for
  idle latency is repeated roughly every 100 ms (a 100 ms pause between requests,
  using the same HTTP client). The reported `latency_download` / `latency_upload`
  is the **arithmetic mean** of the successful samples. It is absent when no
  sample succeeded.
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

**Stability** (coefficient of variation of the interval samples, in %): A+ under 3;
A under 5; B under 8; C under 15; D under 25; otherwise F.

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

- **Byte cap.** The default 256 MiB cap (and 5 second window) means links faster
  than roughly 430 Mbit/s end on `max_bytes` and are reported with low confidence.
  Raise the evidence with `--duration` or `--unlimited-bytes`.
- **HTTP overhead.** The default transport is HTTP/TLS with per-request overhead.
  It measures goodput of that protocol, which can read lower than raw TCP on fast
  links. `--protocol raw` avoids HTTP framing but depends on the server exposing the
  socket protocol.
- **Client limits.** CPU, TLS cost, and the OS network stack can bottleneck a
  multi-gigabit run before the link does. The benchmark suite measures this
  against `iperf3`; see below.
- **Single vantage point.** One client, one server, one moment. Results vary with
  server choice, time of day, Wi-Fi, VPNs and competing traffic. They say nothing
  about other destinations.
- **Third-party servers.** Servers are chosen from the speedtest.net feed by
  distance and reachability. Their capacity and load are outside our control and are
  not verified.
- **Latency is HTTP latency**, packet loss is HTTP request failure, and sampling is
  small (8 samples), so both are coarse.
- **Heuristic grades.** Thresholds are opinionated, were not derived from a
  standard, and use the average rather than the sustained throughput.
- **No certification.** Nothing here is provider-certified or independently audited.
  Third-party validation is the purpose of the benchmark suite, and the results
  published there, not the claims in this document, are the evidence.

## Differences from Ookla Speedtest

netspeed-cli talks to speedtest.net servers but is an independent implementation.
We make no claim that its numbers equal the official Speedtest apps or CLI. Known
differences:

| Area | netspeed-cli | Ookla Speedtest |
|---|---|---|
| Transport | HTTP/TLS by default; raw TCP socket protocol opt-in | Proprietary client protocol (multi-connection TCP, with their own measurement logic) |
| Headline value | Trimmed P90 over 50 ms samples, with the average and median alongside | Their own methodology, documented by Ookla |
| Latency | 8 HTTP round trips, mean | Their own method |
| Grades | Heuristic, profile-based, not certified | Provider and product specific scoring |
| Byte cap | 256 MiB default | Their own limits |
| Certification | None | Commercial product with its own validation |

Any statement that netspeed-cli matches Ookla would need a published, reproducible
benchmark in this repository. The only published benchmark compares against `iperf3`, not Ookla; see below.

## Validation: benchmark suite

[`benchmarks/`](../benchmarks/README.md) compares netspeed-cli's raw TCP transport
with `iperf3` on a controlled link, using the same host for both tools. It publishes
raw data, the environment (link speed, NIC, MTU, shaping), and an explicit list of
where netspeed-cli underperforms. An optional script can run the official Ookla CLI
on the same link for non-commercial research only; its license restrictions are
documented in that README.

Published results live in [`benchmarks/RESULTS.md`](../benchmarks/RESULTS.md). The
like-for-like run (loopback, one macOS host, `--protocol raw`, one stream per tool, raw
data in [`benchmarks/published/`](../benchmarks/published/20261216T034937Z/)) shows the
sustained value at 82.5 % (download) and 75.6 % (upload) of `iperf3` (upload was 43.4 %
before the raw-upload command size was increased). It does **not**
validate the sustained definition as matching `iperf3`; it shows the measurement is
repeatable (spread 0.1 % to 2.5 %) and documents the gap. The cause is not yet
established. An earlier run compared different stream counts and is kept, labeled, in
the same results file.

## Versioning and stability commitment

`methodology_version` follows semantic versioning and is independent of the crate
version.

- **Major**: a metric definition or its computation changed in a way that makes
  results from different versions non-comparable. Examples: a different sustained
  percentile or trimming rule, a different latency statistic, grading from the
  sustained value instead of the average, a different grade threshold.
- **Minor**: a metric or reported field was added without changing existing
  definitions.
- **Patch**: wording and documentation corrections that do not change behavior.

Commitments:

1. Breaking changes to metric definitions trigger a **major** bump.
2. Every methodology change, of any size, is announced in `CHANGELOG.md` and
   recorded in the history below, in the same change that alters the behavior.
3. Results saved by older releases keep working. A result with no recorded version
   is treated as the earliest version whose definitions it matches.

## Version history

| Version | Crate | Change |
|---|---|---|
| 1.0.0 | first release after 0.13.0 | First versioned statement of the definitions above. Describes the behavior of 0.13.0 (sustained throughput, transport, termination reasons, confidence) and adds `methodology_version` to all outputs. No metric definition changed. |
