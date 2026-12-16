# Benchmark environment

The setup for the runs published in [`RESULTS.md`](RESULTS.md). The two **like-for-like**
runs (added 2026-12-16 after the correction described there) are
[`published/20261216T023707Z/`](published/20261216T023707Z/) (one stream each) and
[`published/20261216T024313Z/`](published/20261216T024313Z/) (four streams each); they use
the same host and setup as below, at commit `23c190d`. Two further runs after the raw-upload
change ([`20261216T034937Z`](published/20261216T034937Z/) one stream,
[`20261216T035543Z`](published/20261216T035543Z/) four streams) are at commit `a4a2129`;
the only runtime difference from `23c190d` is `src/transport.rs`. The original runs:
[`published/20261216T013659Z/`](published/20261216T013659Z/) (primary, `--protocol raw`,
3 repetitions) and [`published/20261216T014449Z/`](published/20261216T014449Z/)
(`--protocol http`, 1 repetition). Each directory's `meta.json` holds the same facts as
the harness recorded them.

One run is **not** loopback: [`published/20261216T113808Z/`](published/20261216T113808Z/)
is a before/after check against a real speedtest.net server. The [Link](#link),
[Servers](#servers) and [Commands](#commands) sections below describe the loopback runs;
the real-server run is described in [its own section](#real-server-run-20261216t113808z).

## Link

| | |
|---|---|
| Type | **Loopback** (`lo0`), client and servers on the same host |
| Local or remote | **Local.** No physical NIC, cable, switch or router is involved |
| Capacity | None fixed by a link. Loopback is bounded by CPU and the kernel network stack |
| This is **not** | a LAN or WAN test. Numbers are far above any real link |

## Host

| | |
|---|---|
| Machine | Mac Studio, model identifier `Mac14,13` (`MQH73VC/A`) |
| CPU | Apple M2 Max, 12 cores (8 performance + 4 efficiency) |
| RAM | 32 GiB (`hw.memsize` = 34359738368) |
| OS | macOS 27.2.1 (build 26B131), power: AC |
| Kernel | `Darwin Mac-Studio.local 27.2.0 Darwin Kernel Version 27.2.0: Thu Oct 15 00:00:57 PDT 2026; root:xnu-13432.41.4~25/RELEASE_ARM64_T6020 arm64` (`uname -a`) |
| NIC / driver | Not applicable: traffic never leaves the host on `lo0` |

## Network shaping / traffic control

**None configured.** No `dnctl`/dummynet or `pf` shaping was set up for this run. I did not
inspect the live `pf`/dummynet state, because `pfctl`/`dnctl` need root and were not run.
Linux `tc`/`netem` do not exist on macOS and were not used.

## MTU and offload

`ip link` and `ethtool -k` do not exist on macOS. The equivalent is `ifconfig lo0`:

```
lo0: flags=8049<UP,LOOPBACK,RUNNING,MULTICAST> mtu 16384
	options=1203<RXCSUM,TXCSUM,TXSTATUS,SW_TIMESTAMP>
	inet 127.0.0.1 netmask 0xff000000
	inet6 ::1 prefixlen 128
	inet6 fe80::1%lo0 prefixlen 64 scopeid 0x1
	nd6 options=201<PERFORMNUD,DAD>
```

MTU 16384, RX/TX checksum offload flags set. Kernel TCP defaults read with `sysctl`
(not tuned by me):

| sysctl | value |
|---|---|
| `net.inet.tcp.sendspace` / `recvspace` | 131072 / 131072 |
| `net.inet.tcp.autosndbufmax` / `autorcvbufmax` | 4194304 / 4194304 |
| `net.inet.tcp.mssdflt` | 512 |
| `net.inet.tcp.delayed_ack` | 3 |
| `kern.ipc.maxsockbuf` | 8388608 |

## Software versions

| Tool | Version |
|---|---|
| netspeed-cli | `netspeed-cli 0.14.1`, release build of commit `5020e88` on branch `docs/publish-benchmark-results` (clean tree: `git_tree_dirty: false`). Only `benchmarks/run.sh` differs from `develop` at `33e2ca9` (v0.14.1 plus later docs/hook commits); no runtime code changed |
| iperf3 | `iperf 3.22.1 (cJSON 1.7.15)`, Homebrew bottle |
| Rust | `rustc 1.95.0 (59807616e 2026-04-14)`, `cargo 1.95.0` |
| Ookla CLI | **Not used** (see [`RESULTS.md`](RESULTS.md#ookla-comparison)) |
| Methodology | See `docs/METHODOLOGY.md` (the version is in the netspeed-cli JSON output) |

## Servers

| | |
|---|---|
| iperf3 | `iperf3 -s -p 5201` on the same host, started by `run.sh` |
| netspeed-cli server | `examples/bench_server` from this repository on `127.0.0.1:8080` (HTTP and raw TCP on one port). A benchmark fixture: standard library only, one thread per connection, no TLS or auth. It is **not** a speedtest.net server |
| Specs | Same machine as the client (above). Client and both servers compete for the same CPU |

## Commands

From `run.log` and `meta.json` (per repetition, strictly sequential, tools interleaved):

```
iperf3 -c 127.0.0.1 -p 5201 -t 30 -P <N> -O 0 -R -J   # download (-R: server sends, client receives)
netspeed-cli --server-url http://127.0.0.1:8080 --protocol raw --duration 30s [--single] --format json --no-history --no-live-ui
iperf3 -c 127.0.0.1 -p 5201 -t 30 -P <N> -O 0 -J      # upload (client sends)
```

Like-for-like pairings: `-P 1` with `--single`, and `-P 4` with no flag (netspeed-cli's
default is 4 streams). The original runs (`20261216T013659Z`, `20261216T014449Z`) used
no `-P` (iperf3 default, 1 stream) and no `--single` (netspeed-cli default, 4 streams),
so they were **not** like-for-like. Their `run.log` shows no `-P`.

`netspeed-cli` measures download then upload in **one** invocation (30 s each), which is
what `--no-upload` and `--no-download` would split into two. The harness does not split
them, so each invocation is one sample of each direction. The HTTP run uses the same
command with `--protocol http`.

Note on direction: `iperf3` *without* `-R` makes the client **send**, so it is the upload
measurement, and `-R` is the download measurement. Both throughput figures in
`RESULTS.md` use the iperf3 **receiver-side** value, as `benchmarks/README.md` states.

## Test window (UTC)

| Run | Start | End |
|---|---|---|
| Raw, 3 repetitions (original, default streams) | 2026-12-16 01:36:59 | 2026-12-16 01:43:00 |
| HTTP, 1 repetition (original) | 2026-12-16 01:44:49 | 2026-12-16 01:46:49 |
| Raw, 3 repetitions, one stream each | 2026-12-16 02:37:07 | 2026-12-16 02:43:08 |
| Raw, 3 repetitions, four streams each | 2026-12-16 02:43:13 | 2026-12-16 02:49:13 |
| After the upload change: one stream each | 2026-12-16 03:49:37 | 2026-12-16 03:55:37 |
| After the upload change: four streams each | 2026-12-16 03:55:43 | 2026-12-16 04:01:43 |
| Real server, before and after the upload change (4 repetitions each, both modes) | 2026-12-16 11:38:08 | 2026-12-16 11:43:56 |
| Four-server check: 46145, 77251, 46699 (3 repetitions each, both modes) | 2026-12-16 14:38:55 | 2026-12-16 14:52:35 |
| Download chunk size check: 46145, 77251, 46699, 46810 (3 repetitions each, both modes) | 2026-12-16 15:33:44 | 2026-12-16 15:51:39 |

## Real server run (20261216T113808Z)

| | |
|---|---|
| Link | The host's normal outbound internet path to a public server. **Not characterised**: link type, capacity, any shaping and the route were not inspected |
| Server | speedtest.net ID 46810, Rogers, Markham, ON, `stmarkham.rogers.com:8080` (raw TCP). Reported distance 5.08 km, ping 6.9 to 10.1 ms. A third-party server whose load was not controlled |
| Client | Same Mac Studio as above. Binaries `bbceaa3` ("before") and `6769639` ("after"), both release builds, same `rustc` 1.95.0 |
| Command | `netspeed-cli --server 46810 --protocol raw --duration 10s --no-history --quiet --format json --timeout 15 [--single]` (exact lines in that run's `run.log`) |
| Order | Interleaved, which build goes first alternates each repetition |
| Not recorded | Load average and background processes during this run (not captured), unlike the loopback runs |
| Shell | Raw TCP failed at DNS lookup inside the Claude Code Bash sandbox, so these commands ran **without** it, from the same interactive session |
| Redactions | Client IP and location in the JSON; local paths in `run.log` and `run-real.sh`. See that run's `meta.json` |

## Uncontrolled factors

- The runs were started from an **interactive developer session** (Claude Code shell
  sandbox, Seatbelt) on a desktop Mac that was also in use. Not isolated.
- Load average was **6.02 / 5.08 / 4.61** (1/5/15 min) right after the runs. A process
  listing taken afterwards showed Spotlight indexing (`mds`-family, 168.5 % CPU) and
  `mediaanalysisd` (75.4 %) running. Whether they overlapped the 01:37–01:47 window cannot
  be proven from this data, so treat background CPU load as present and unquantified.
- The client, `bench_server` and `iperf3` share 12 cores. No CPU pinning.
- No Wi-Fi or Ethernet involvement, so no radio or switch variance, but also no
  evidence about any physical link.
