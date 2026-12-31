# Benchmark suite: netspeed-cli vs iperf3

This suite checks netspeed-cli's throughput numbers against `iperf3` on a link you
control. `iperf3` is the baseline because it is open source, widely trusted, and
measures raw TCP goodput without HTTP overhead. It exists so claims about
netspeed-cli can be reproduced and challenged, not to produce a flattering number.

The measurement definitions being validated are in
[`docs/METHODOLOGY.md`](../docs/METHODOLOGY.md). Results, including the cases where
netspeed-cli loses, are in [`RESULTS.md`](RESULTS.md). The published runs, their environment and their raw data
are in [`RESULTS.md`](RESULTS.md), [`ENVIRONMENT.md`](ENVIRONMENT.md) and
[`published/`](published/). Use `NS_SINGLE=1 IPERF_STREAMS=1` (or `IPERF_STREAMS=4`) so both
tools use the same number of connections: `iperf3` defaults to 1 stream and
netspeed-cli to 4, and a comparison between the defaults is not like-for-like.

One published run is **not** produced by `run.sh`: a before/after check against a real
speedtest.net server, with no `iperf3`
([`published/20261216T113808Z/`](published/20261216T113808Z/), plus three further servers in
`published/20261216T143855Z/`, `20261216T144316Z/` and `20261216T144754Z/`, described in
[`RESULTS.md`](RESULTS.md#real-server-check-before-and-after-the-raw-upload-change)). It
ships its own `run-real.sh` and `summarize.py`, and its client IP and location are
redacted.

> These are not the `cargo bench` micro-benchmarks. Those are in
> [`BENCHMARK.md`](../BENCHMARK.md) and measure CPU cost of internal functions.

## What is compared

Per run, never concurrently, against the **same host**:

| Step | Command |
|---|---|
| iperf3 download | `iperf3 -c HOST -t 30 -P $IPERF_STREAMS -R -J` (server sends, client receives) |
| iperf3 upload | `iperf3 -c HOST -t 30 -P $IPERF_STREAMS -J` (client sends, server receives) |
| netspeed-cli | `netspeed-cli --server-url http://HOST:PORT --protocol raw --duration 30s [--single] --format json --no-history` |

iperf3's **receiver-side** `bits_per_second` is used for both directions, since that
is what netspeed-cli counts (bytes that arrived). netspeed-cli's headline *sustained*
value, its median and its plain average are all reported, because sustained is a
trimmed percentile and can read above the average (see the methodology).

Each configuration runs **at least 3 times**; the summary reports median, min, max and
spread (`(max - min) / median`).

### How netspeed-cli reaches the same host

netspeed-cli normally discovers speedtest.net servers, so it cannot be pointed at an
iperf3 host. For benchmarks it has a hidden `--server-url` option that skips
discovery and measures one explicit server (it also skips the client-IP lookup, so no
third-party requests are made). This repository ships a small speedtest-compatible
server for that purpose, `examples/bench_server.rs`. It serves HTTP and the raw TCP
socket protocol on one port.

`bench_server` is a **benchmark fixture**: no TLS, no authentication, one thread per
connection. It is not a production server and a result obtained against it says
nothing about speedtest.net servers. What it validates is netspeed-cli's *client-side*
measurement and transport against a known-good reference on a known link.

It can also misbehave on purpose, to show how netspeed-cli reports a slow or broken server.
Never use these options for a benchmark:

```sh
# Each connection gets 1 MB/s:
cargo run --example bench_server -- --rate 1M
# Go silent after 1 MB of test data on a connection, and leave the connection open:
cargo run --example bench_server -- --silent-after 1M
# Reset every second connection that carries test data after 1 MB:
cargo run --example bench_server -- --reset-after 1M --every 2
```

netspeed-cli opens separate connections for the warm-up when it uses raw TCP, so `--every`
counts those too. The server counts what it has sent or read, so socket buffers can put a client a
little ahead of the limit during uploads. A reset discards data that is still on its way, so on a
slow link a download can end well before the limit. To see an HTTP download fail with
`--silent-after`, give the test a `--duration` longer than `--timeout` (10 seconds by default).

## Requirements

| Needs | For |
|---|---|
| `iperf3` (3.x) | the baseline |
| `cargo` / Rust (see `rust-toolchain.toml`) | building netspeed-cli and `bench_server` |
| `python3` (3.9+) | `compare.py` and environment capture; standard library only |
| Linux or macOS, `bash` | `run.sh` (written for bash 3.2+) |

Linux is the supported platform for published numbers. On macOS the script runs, but
loopback behavior and NIC detection differ.

## Run it

```sh
# Loopback: starts iperf3 and bench_server for you. About 7 minutes.
LINK_DESC="loopback, same host" benchmarks/run.sh

# Shorter smoke test (not a result):
RUNS=1 DURATION=5 LINK_DESC="smoke test" benchmarks/run.sh
```

For a real link, run the servers on the **other** end and point the client at it:

```sh
# on the server machine
iperf3 -s -p 5201 &
cargo run --release --example bench_server -- 0.0.0.0:8080
# bench_server has no authentication: use a private network or firewall it.

# on the client machine
HOST=192.0.2.10 \
LINK_DESC="1GbE LAN, Cat6, one switch" \
LINK_SPEED_MBPS=1000 \
benchmarks/run.sh
```

`START_SERVERS` defaults to `1` for a local `HOST` and `0` otherwise. Other knobs
(`RUNS`, `DURATION`, `IPERF_PORT`, `NS_PORT`, `IPERF_OMIT`, `NIC`, `MTU`, `SHAPING`,
`BUILD`, `RESULTS_ROOT`) are documented at the top of `run.sh`.

**Expected runtime:** about `RUNS x (4 x DURATION + 20)` seconds: with the defaults
(3 runs, 30 s) roughly 7 to 8 minutes. Build time is extra.

### Output

Everything lands in `benchmarks/results/<UTC timestamp>/`:

| File | Content |
|---|---|
| `iperf3-download-N.json`, `iperf3-upload-N.json` | raw iperf3 output per run |
| `netspeed-N.json` | raw netspeed-cli JSON per run (download and upload) |
| `run.log` | exact command lines, UTC start/end times and exit code of every measured command |
| `*.err`, `*-server.log` | stderr and server logs |
| `meta.json` | host, kernel, CPU, NIC, MTU, link speed, shaping, versions, git commit, exact commands |
| `summary.json` | machine-readable comparison (`netspeed-benchmark-summary/1`) |
| `summary.md` | the comparison table and findings |

`benchmarks/results/` is git-ignored. To publish a run, copy its directory to
`benchmarks/published/<UTC timestamp>/` and add it to [`RESULTS.md`](RESULTS.md)
(see [Publishing a result](#publishing-a-result)). The summary can be regenerated from
the raw files at any time: `python3 benchmarks/compare.py <run directory>`.

## Probe benchmark (`NS_TARGET=probe`)

Issue #247 asks for a controlled benchmark of `netspeed-probe` over a real private link.
`run.sh` supports it with `NS_TARGET=probe`: netspeed-cli measures a running Probe with
`--probe-url`, interleaved with `iperf3` exactly as above. It needs two distinct,
non-loopback hosts; it never starts a server for you.

```sh
# on the server machine (private address only; no authentication, plain HTTP)
iperf3 -s -p 5201 &
./target/release/netspeed-probe --listen 192.0.2.10:8787 --allow-non-loopback \
    --max-total-bytes 64GiB   # the 2 GiB default ends a 30 s run on a fast link

# on the client machine
HOST=192.0.2.10 NS_TARGET=probe NS_SINGLE=1 IPERF_STREAMS=1 NS_UNLIMITED_BYTES=1 \
PROBE_ARGS="--max-total-bytes 64GiB" \
LINK_DESC="1GbE LAN, Cat6, one switch" LINK_SPEED_MBPS=1000 \
benchmarks/run.sh
```

What differs from the `bench_server` runs, and must be stated next to any number:

- The Probe speaks **HTTP only** (`--protocol http`); the iperf3 baseline is raw TCP. The
  gap includes HTTP framing, so it is not a pure client-versus-iperf3 gap. For an
  HTTP-to-HTTP view, also run `NS_PROTOCOL=http benchmarks/run.sh` against `bench_server`
  on the same link and compare the two.
- The Probe caps one request at `--max-request-bytes` (32 MiB default) and the process at
  `--max-total-bytes`. A run that hits a cap ends on `max_bytes` or `429`; record the
  Probe flags in `PROBE_ARGS`, since the script cannot see them. Restart the Probe between
  runs if you keep the default total cap.
- `meta.json` records `methodology_versions_emitted` and `probe_versions_seen` from the
  actual output. Do not copy 2.0.0 from the documentation.

To publish: copy the run with addresses redacted, then check it by eye.

```sh
python3 benchmarks/redact_run.py benchmarks/results/<UTC> benchmarks/data/probe/<UTC> \
    --redact <client hostname> --redact <server hostname>
```

`benchmarks/data/probe/` holds Probe runs (redacted at copy time). Earlier loopback and
speedtest.net runs stay in `published/`, which holds unredacted loopback data. Link each
number in `RESULTS.md` to the file under `data/probe/<UTC>/` it came from. Start from
[`PROBE_RESULTS_TEMPLATE.md`](PROBE_RESULTS_TEMPLATE.md).

## Controlled link requirements

A comparison is only as good as the link description. Record all of:

- **Link:** loopback, LAN (speed, cable, number of switches), or WAN (provider, plan).
- **Link speed**, **NIC** (driver and model) and **MTU** on both ends where possible.
  `run.sh` detects these on Linux and macOS and records "unknown" otherwise, in which
  case fill them in by hand.
- **Shaping:** any `tc qdisc`, rate limit, or ISP traffic management. `run.sh` records
  the `tc qdisc` on Linux; add `SHAPING="tc tbf rate 500mbit"` for anything else.
- **Other traffic** on the link during the run.
- **Client and server CPU model.** At several Gbit/s the client can be the bottleneck.

Recommended environments, in order of value:

1. **Loopback.** Isolates client CPU and software overhead, not the network.
   Numbers are far above any real link; useful for "does the client keep up", not for
   "is the number right for a 1 Gbit/s line".
2. **LAN gigabit (or faster).** A real link with known capacity. The best test of
   whether netspeed-cli reports what the link carries.
3. **A WAN link with a server you control** (a VPS running `iperf3 -s` and
   `bench_server`). Shows behavior under latency and loss. Results vary with the path,
   so repeat at different times.

## Where netspeed-cli is expected to underperform iperf3

Stated up front, and the suite will surface it if it holds:

- **Default HTTP transport.** The default `--protocol http` adds HTTP/TLS framing and
  per-request overhead. This suite measures `--protocol raw`, which is the closest
  netspeed-cli gets to iperf3. Expect HTTP to read lower, especially above 1 Gbit/s.
  Re-run with `NS_PROTOCOL=http benchmarks/run.sh` to quantify it.
- **The 256 MiB default cap.** Without `--duration` or `--unlimited-bytes`, a fast link
  finishes on `max_bytes` after only a few samples and reports low confidence. The
  suite uses `--duration`, so it does not show this; the default policy does.
- **Client-side limits.** netspeed-cli is one process with a Tokio runtime; iperf3 is
  tuned C. At multi-gigabit speeds expect netspeed-cli to be CPU-bound earlier.
- **Server effects.** `bench_server` uses one thread per connection and the standard
  library. It can bottleneck before the link does at very high speeds, which would
  lower netspeed-cli's number and not iperf3's. Compare against a faster server before
  blaming the client.
- **Sustained can read above the average.** Trimming the bottom 30% means sustained can
  exceed the plain average (and iperf3's average) on a link with dips. `summary.md`
  flags a result above iperf3 as suspicious instead of calling it a win.

## Publishing a result

1. Run with `RUNS>=3`, a real `LINK_DESC`, and `DURATION` of at least 30.
2. Check `summary.md` and `meta.json`: no failed runs, link details filled in,
   `git_tree_dirty` is `false`.
3. Copy the directory to `benchmarks/published/<UTC timestamp>/`. **Keep every raw file**:
   publish the data, not only the summary.
4. Add a section to [`RESULTS.md`](RESULTS.md) with the table, the link description,
   an interpretation, and **every finding that is unfavorable to netspeed-cli**.
5. Do not edit numbers by hand. If something is wrong, rerun.

## Optional: Ookla Speedtest CLI

`benchmarks/ookla.sh` can run the official Ookla `speedtest` binary next to
netspeed-cli.

> **Non-commercial research use only.** The Ookla Speedtest CLI is licensed by Ookla
> under its own EULA and terms, which restrict commercial use and redistribution.
> This repository does not include, bundle or redistribute it. Do not publish Ookla
> output as part of any commercial artifact, package, release, or marketing. The
> script is disabled unless you set `OOKLA_RESEARCH=1`, writes to
> `benchmarks/results/ookla/` (git-ignored and excluded from the published crate), and
> drops a `NOTICE.txt` into every run.

It is **not** part of `run.sh` and its output is not comparable with the loopback or
LAN iperf3 run: Ookla measures the Internet path to a server it chooses. Use it only to
compare netspeed-cli and Ookla against a real server on the same WAN link at the same
time, and treat any gap as a question, not a conclusion. Nothing in this repository
claims that netspeed-cli matches Ookla; that would require a published, reproducible
benchmark here, and there is none.

## Tests

`compare.py` has unit tests that use synthetic numbers to check the arithmetic and the
findings (they are never published as results):

```sh
python3 -m unittest scripts.test_bench_compare
```

`run.sh` and `ookla.sh` are checked with `shellcheck` in CI.
