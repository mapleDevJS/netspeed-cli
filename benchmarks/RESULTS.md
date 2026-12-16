# Benchmark results

One published run: netspeed-cli v0.14.1 against `iperf3` on **loopback, on one macOS
host**, 2026-12-16 (UTC). Results are **specific to this environment** and are not a
general accuracy claim.

## Summary

On loopback, netspeed-cli's `--protocol raw` transport **read lower than `iperf3`** in
both directions: **75.6 %** of `iperf3` for download and **48.3 %** for upload (headline
*sustained* value against `iperf3` receiver-side goodput, median of 3 runs). Both tools
were highly repeatable (spread 0.4 % to 0.6 %), every netspeed-cli run ended on its
30 s duration with high confidence, and the gap is therefore a stable difference, not
noise. The data does **not** support saying netspeed-cli "matches `iperf3`" here. It
does show that `--duration` lets a run go past the default cap at 86 Gbit/s without
hitting it. Where the gap comes from (client, the `bench_server` fixture, or the
transport) is **not established** by this run.

- Environment: [`ENVIRONMENT.md`](ENVIRONMENT.md)
- Raw data: [`published/20261216T013659Z/`](published/20261216T013659Z/) (raw transport,
  3 runs) and [`published/20261216T014449Z/`](published/20261216T014449Z/) (HTTP, 1 run)
- Each directory contains the raw `iperf3` JSON, the raw netspeed-cli JSON, `run.log`
  (exact commands, UTC times, exit codes), `meta.json`, `summary.json` and `summary.md`.

## Results

Raw transport, 3 repetitions per direction, 30 s per phase, `--protocol raw`
(commit `5020e88`, clean tree). Values in Mbit/s from the raw JSON files; `iperf3` is the
receiver-side `end.sum_received.bits_per_second`. Spread is (max - min) / median.

| Direction | Tool / metric | Median | Min | Max | Spread |
|---|---|---|---|---|---|
| download | iperf3 | 114,163.7 | 113,564.2 | 114,240.5 | 0.6 % |
| download | netspeed-cli **sustained** | 86,361.3 | 86,123.4 | 86,548.2 | 0.5 % |
| download | netspeed-cli median | 82,776.0 | 82,581.3 | 82,827.9 | 0.3 % |
| download | netspeed-cli average | 82,808.0 | 82,589.9 | 83,008.4 | 0.5 % |
| download | netspeed-cli p90 | 87,326.4 | 87,151.0 | 87,349.2 | 0.2 % |
| download | netspeed-cli peak | 93,816.8 | 91,747.3 | 93,817.4 | 2.2 % |
| upload | iperf3 | 105,415.7 | 105,065.0 | 105,528.0 | 0.4 % |
| upload | netspeed-cli **sustained** | 50,873.0 | 50,715.7 | 50,984.4 | 0.5 % |
| upload | netspeed-cli median | 50,349.2 | 50,254.0 | 50,434.4 | 0.4 % |
| upload | netspeed-cli average | 50,371.4 | 50,240.9 | 50,489.9 | 0.5 % |
| upload | netspeed-cli p90 | 51,043.2 | 50,877.0 | 51,138.1 | 0.5 % |
| upload | netspeed-cli peak | 52,840.9 | 52,707.0 | 56,583.6 | 7.3 % |

netspeed-cli run metadata (all 3 runs agree):

| Direction | `transport` | `confidence` | `termination_reason` | `sample_count` | sustained vs iperf3 | average vs iperf3 |
|---|---|---|---|---|---|---|
| download | `raw_tcp` | `high` x3 | `duration` x3 | 599, 599, 599 | **75.6 %** | 72.5 % |
| upload | `raw_tcp` | `high` x3 | `duration` x3 | 599, 599, 599 | **48.3 %** | 47.8 % |

Per-run netspeed-cli *sustained* values (Mbit/s): download 86,548.2 / 86,123.4 / 86,361.3,
upload 50,984.4 / 50,873.0 / 50,715.7. Per-run `iperf3`: download 113,564.2 / 114,240.5 /
114,163.7, upload 105,065.0 / 105,528.0 / 105,415.7 (run order 1, 2, 3). Sender-side
`iperf3` values differ from receiver-side by at most 0.1 Mbit/s here.

The sustained value is a trimmed percentile and reads about 4 % above the plain average
for download (86,361.3 against 82,808.0). Quoting the average instead, as in the last
column, makes the gap slightly larger, not smaller.

## Transport comparison

Same host, same command with `--protocol http`, **one repetition only** (so no spread
and no median; read it as an observation, not a measurement of variance), run
`20261216T014449Z`:

| Direction | iperf3 | netspeed-cli raw (median of 3) | netspeed-cli HTTP (1 run) | HTTP vs iperf3 |
|---|---|---|---|---|
| download, sustained | 114,365.1 | 86,361.3 | 77,308.2 | 67.6 % |
| upload, sustained | 105,458.4 | 50,873.0 | 78,824.1 | 74.7 % |

(`iperf3` numbers in this column are from the HTTP run's own `iperf3` passes, taken just
before and after the netspeed-cli pass.) HTTP run metadata: `transport` `http`,
`confidence` `high`, `termination_reason` `duration`, `sample_count` 599 (download) and
598 (upload).

Interpretation, limited to what was measured:

- Download: raw read higher than HTTP (86,361.3 against 77,308.2), in line with HTTP
  framing costing something.
- Upload: HTTP read **higher** than raw (78,824.1 against 50,873.0), the opposite of
  what the README expects. This is one HTTP run, so the size of the difference is not
  established, but it is 1.55 times the raw median and far outside the 0.5 % raw spread.
  The cause is unknown. Candidates are the raw upload path in the client and how
  `bench_server` reads raw uploads (one thread per connection). This run cannot tell
  them apart. It is the most useful lead for follow-up work.
- Raw TCP connected and completed on every run. No failure to connect on port 8080 was
  observed. (The server was local, so this says nothing about firewalls on other links.)

## Where netspeed-cli underperforms

Every unfavorable observation from this run:

1. **Lower sustained throughput than `iperf3`, both directions, on this link.** Raw
   transport: 75.6 % (download) and 48.3 % (upload), far below the harness's 95 %
   tolerance. The upload gap is large. The harness's own finding for both directions is
   "netspeed-cli UNDERPERFORMS here". HTTP, one run: 67.6 % (download), 74.7 % (upload).
2. **Raw upload is much slower than HTTP upload** (50,873.0 against 78,824.1 Mbit/s;
   HTTP is one run). See the interpretation above.
3. **Download peak and upload peak are noisy.** Upload peak ranged from 52,707.0 to
   56,583.6 (7.3 % spread) while the other metrics stayed within 0.5 %. Peak is a
   single-sample statistic, so this is expected, but peak should not be quoted as a
   speed.
4. **Possible fixture limit.** `bench_server` is a standard-library, thread-per-connection
   fixture. At 50 to 86 Gbit/s it may bound the result before the client does, which
   would lower netspeed-cli's number and not iperf3's. This was **not** checked (no
   faster server, no CPU profiling), so the gap cannot be attributed to the client.

Observed and **not** a problem in this run:

- **Higher variance than `iperf3`:** no. Sustained spread 0.5 % against 0.6 % and 0.4 %
  for `iperf3`.
- **Safety timeout hit:** no. All 7 netspeed-cli runs ended on `duration`.
- **Low confidence:** no. All 7 runs reported `high`.
- **Raw TCP connection failure:** none (see above).
- **Sustained above the average:** yes, by about 4 % (download), as the methodology
  describes; it never exceeded `iperf3`, so it did not flatter the result.

## Ookla comparison

**Not run.** The optional comparison needs Ookla's proprietary `speedtest` CLI (not
installed here; its license restricts it to non-commercial use and forbids
redistribution) and a WAN path to a server Ookla chooses, which is a different
measurement from this loopback run. Nothing here compares netspeed-cli with Ookla, and
**no claim of Ookla equivalence is made.** If one is run later, it must be a separate,
clearly labeled table and directory marked "Non-commercial research use only. Ookla CLI
results are not bundled into any commercial artifact." (see
[`ookla.sh`](ookla.sh) and the [README](README.md#optional-ookla-speedtest-cli)).

## Limitations

- **One vantage point, one link, one host.** An Apple M2 Max Mac Studio on macOS 27.2.1.
  Linux, other CPUs and other kernels may differ.
- **Loopback is not a network.** There is no latency, loss, NIC or switch. 86 and
  114 Gbit/s are software-stack numbers; they say nothing about a 1 GbE or WAN line.
- **Different protocols.** `iperf3` measures raw TCP goodput. netspeed-cli measures
  through its Speedtest-style protocol (here against `bench_server`, **not**
  speedtest.net), so the tools do different work per byte even on `--protocol raw`.
- **Background load.** The client, both servers and an active desktop session shared the
  CPU, and Spotlight indexing was seen running around the time (see
  [`ENVIRONMENT.md`](ENVIRONMENT.md#uncontrolled-factors)). The effect is unquantified.
  Both tools' low spread (under 1 %) suggests it was small, which is not proof.
- **Time of day.** One window of about 11 minutes. Not repeated at other times.
- **Sample size.** 3 repetitions for raw, **1** for HTTP.
- **Fixture, not production server.** `bench_server` validates the client's measurement
  and transport against a known reference, and nothing about speedtest.net servers.
- **No profiling.** The causes of the gaps are open questions.

## Reproduction

```sh
# Build and run (starts iperf3 -s and bench_server itself). About 8 minutes.
LINK_DESC="loopback (lo0), same host, macOS; not a WAN test" RUNS=3 DURATION=30 \
  benchmarks/run.sh

# HTTP transport, 1 repetition
NS_PROTOCOL=http RUNS=1 DURATION=30 BUILD=0 \
  LINK_DESC="loopback (lo0), same host, macOS; not a WAN test; HTTP transport, 1 repetition" \
  benchmarks/run.sh

# Regenerate a summary from the committed raw files
python3 benchmarks/compare.py benchmarks/published/20261216T013659Z
python3 benchmarks/compare.py benchmarks/published/20261216T014449Z
```

Requires `iperf3` 3.x (published run: 3.22.1), a Rust toolchain, `python3` 3.9+ and
`bash`. Output goes to `benchmarks/results/<UTC timestamp>/` (git-ignored); the two
published runs were copied unchanged to `benchmarks/published/`. Every number above comes
from `summary.json` or the raw JSON files in those directories. Nothing was edited by hand.

## Standing caveats

- The default `--protocol http` and the default 256 MiB cap are **not** what the
  headline suite measures (it uses `--protocol raw --duration`).
- `bench_server` can limit throughput at very high speeds; that would lower
  netspeed-cli's number and not iperf3's.
- One link, one time. Repeat on other links and at other times before generalizing.
