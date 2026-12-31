# How blip v0.12.0 measures and how it was validated

Source reading of [picogeeks/blip](https://github.com/picogeeks/blip) at tag
[`v0.12.0`](https://github.com/picogeeks/blip/tree/v0.12.0) (commit `307e83f`), done on 2026-12-30.
Nothing from that repository was built, installed or run. "Documented" means its own documents say
so; "code" means the cited lines do it. Statements about network contacts come from reading the
source, not from a packet capture.

## Short answer

- **Upload speed** normally comes from server responses. Each finished POST adds its full size to a
  running total, and the speed is a least-squares slope over those points after warm-up. When there
  are too few points, the code can fall back to bytes read into the request body. The result does
  not say which method was used.
- **Upload volume** is not a pure count of acknowledged bytes. It is the larger of the acknowledged
  bytes and an estimate (reported speed × phase time), capped at the bytes read into request bodies.
- **Loss under load** is sampled at a nominal 40 packets per second. The `25` in the code is an
  interval in milliseconds, so documents and code agree. It runs only against Cloudflare.
- **iperf3 comparison:** five emulated Linux paths in CI. Each published profile has one iperf3 run
  per direction and one blip run. For v0.12.0 the four loss-free profiles are within −0.8%
  to +1.5% of iperf3, and the 4%-loss profile is +5.3% down and +3.0% up. No published iperf3
  comparison uses a physical link.
- **Isolation:** possible with `--serve` on one side and a non-interactive client on the other. The
  interactive client still contacts public hosts when the test server is private.

## Documented claim versus code

| Metric | Documented | What the code does |
| --- | --- | --- |
| Idle latency | Median of 16 paced HTTP probes on a warm connection, minus Cloudflare's reported server time ([methodology L13][m13]) | Agrees. One warm-up request, then 16 sequential requests at least 50 ms apart ([L835–L954][e835]). The timer covers the request and draining a small body. `cfRequestDuration` is subtracted when present; `blip --serve` does not send it. |
| Latency under load | Six workers, a probe every 150 ms (100 ms in `--bufferbloat`), launched "even when an earlier probe is stalled" ([methodology L18][m18]) | Mostly agrees. A tick is dropped, not queued, when all six workers are busy ([L4004–L4006][e4004], [L4163–L4185][e4163]); at 150 ms that needs round trips of roughly 0.9 s. Probes use their own connections, separate from the transfers. Errors before 4.5 s are discarded and not counted ([L4105–L4117][e4105]). |
| Loaded latency window | Warm-up excluded | Agrees when at least four later samples exist; otherwise all samples are used ([bufferbloat.rs L76–L85][b76]). There is no upper cut-off, so a few probes sent while transfer threads stop (up to 350 ms) can be included ([L1690–L1692][e1690], [L1095–L1103][e1095]). |
| Download | 100 ms samples, warm-up excluded, 10% trimmed mean ([methodology L32][m32]) | Agrees. It counts HTTP body bytes read by the client ([L1469–L1474][e1469]) and starts timing at the first payload byte. The mean drops 10% at each end; short runs use simpler fallbacks ([L2561–L2597][e2561]). |
| Upload speed | Least-squares slope over chunks confirmed with `HTTP 200 OK`; short runs use a "wire-drain delta" ([methodology L33–L38][m33]) | The main path agrees. The fallback measures body bytes read by the HTTP client, not bytes seen on the wire. See below. |
| Upload volume | "clamped to honest wire-transferred volume" ([methodology L38][m38]) | Partly an estimate. See below. |
| Idle loss, Cloudflare | 200 STUN packets at 20 ms, or 400 at 15 ms in soak mode, with ICMP then HTTP fallback ([methodology L16–L17][m16]) | Agrees ([L856–L865][e856], [L979–L1005][e979]). A result of 99.9% or more is treated as blocked if HTTP probes worked. |
| Idle loss, other servers | OS ICMP, 50 or 100 probes, then HTTP | Agrees ([L866–L873][e866], [L3954–L3966][e3954]). HTTP fallback has 16 probes, so its smallest step is 6.25 points. |
| Loss under load | 40 packets per second on Cloudflare ([methodology L16][m16]) | Agrees. It is absent for every other server, including `blip --serve`, and when idle loss did not come from STUN ([L1021][e1021]). |

### Upload speed and volume

1. A counter increases when the HTTP client *reads* the request body
   ([L2751–L2769][e2751]). These bytes may still be in local buffers.
2. When a POST returns without an error, the whole chunk size and the time are logged as
   acknowledged ([L1839–L1859][e1839]). The code does not compare the status with 200; the HTTP
   library returns an error for 400 and above.
3. The reported speed uses the first method that applies ([L2125–L2144][e2125]):
   - slope over acknowledged chunks after warm-up. This needs three points over at least 1.2 s, or
     two over at least 1.8 s ([L2445–L2477][e2445]);
   - the same slope with a shorter, 0.8 s warm-up;
   - **body bytes read** since warm-up, if that window is at least 1.5 s;
   - acknowledged bytes divided by phase time;
   - body bytes read divided by phase time.
4. The reported volume ([L2146–L2153][e2146]) is `max(acknowledged, speed × time)` limited to body
   bytes read. With no acknowledgement, it is the estimate under the same limit.

The JSON output has speed, volume and elapsed time ([cli.rs L1372–L1409][c1372]), but no field for
the method used or for acknowledged bytes alone.

The published data fit this reading. In three v0.12.0 kernel profiles `up_mb` equals
`up_mbps × up_elapsed_s ÷ 8` to rounding (23.7, 23.9 and 21.1 MB; our arithmetic). In the user-space
simulator, `up_mb` was at or below the bytes the server counted in all six v0.12.0 profiles, by up
to about 6% (1.5 against 1.6 MB; 75.4 against 79.15 MB). The server count can include a last chunk
that was never acknowledged.

### Packet rate for loss under load

Both transfer phases pass `25` ([L1076–L1083][e1076], [L1197–L1204][e1197]) to a parameter named
`interval_ms`, which becomes a `Duration` in milliseconds ([L3672–L3690][e3672]). 1000 ÷ 25 = 40 per
second. This is a ceiling: if the loop falls behind, missed sends are skipped
([L3719–L3740][e3719]). Packets sent less than one second before the final drain ends are not scored,
and at least 10 scored packets are required ([L3784–L3834][e3784]).

## Validation evidence

### What is published, and where

| Source | Content |
| --- | --- |
| [Ledger at the tag][ledger-tag] | v0.10.2, v0.11.0 and v0.11.1. **No v0.12.0 entry and no 2.5 Gbps result.** |
| [Ledger on `main`, commit `4f568e5`][ledger-main] | The same three entries plus v0.12.0 (dated 2026-12-29). The [public page][page] shows this version. |

The [methodology at the tag][m101] says v0.12.0 was checked against `iperf3 -P 16` at 2.5 Gbps. The
figures for that are only in the later ledger. The v0.12.0 entry names commit `71ffca3`, whose file
tree is identical to the tag's. GitHub lists the linked run,
[52411923909](https://github.com/picogeeks/blip/actions/runs/52411923909), as a successful manual run
at that commit.

All entries come from a [manual GitHub Actions job][wf] on `ubuntu-latest`. The candidate must pass
stages 1 and 2 before the ledger step runs, so this job cannot publish a failing candidate. Failures
of the older baseline are kept: v0.10.2 is recorded with 2 of 6 and 3 of 4 profiles passed.

| Stage | Path | Reference | Runs per profile or tool |
| --- | --- | --- | --- |
| 1, synthetic | Loopback, Python rate limiter and added delays ([script][s1]) | Configured values | 1 |
| 2, kernel | Three network namespaces on one VM, `htb` + `netem` ([script][s2]) | iperf3 (speed), irtt (delay, loss) | 1 iperf3 per direction, then 1 blip |
| 3, field | CI runner to public servers ([script][s3]) | Ookla CLI, used as "ref" | 2 shuffled rounds, median |

Only stage 2 uses iperf3. The tools run one after another, not at the same time. The iperf3 upload
reference is the sender's figure (`sum_sent`); download uses the receiver's
([L454–L466][s2-iperf]).

### Stage 2, v0.12.0: blip against iperf3

Values are Mbps, download / upload. Differences are computed here from the ledger.

| Emulated path | iperf3 | blip | Difference | Allowed |
| --- | --- | --- | --- | --- |
| 50/25, 20 ms, `fq_codel` | 47.58 / 23.33 | 47.79 / 23.67 | +0.4% / +1.5% | ±18% |
| 100/100, 40 ms, `fq_codel` | 93.45 / 95.42 | 92.70 / 94.66 | −0.8% / −0.8% | ±18% |
| 2500/2500, 20 ms, `fq_codel` | 2391.56 / 2392.62 | 2391.05 / 2393.24 | −0.02% / +0.03% | −20% to +10% |
| 50/25, 20 ms, deep FIFO | 47.84 / 23.59 | 47.49 / 23.87 | −0.7% / +1.2% | ±18% |
| 50/25, 20 ms, 4% loss | 19.53 / 13.63 | 20.56 / 14.04 | +5.3% / +3.0% | ±35% |

- Idle latency was within 0.1 ms of the configured delay in all five profiles (allowed: ±8 ms).
- On the 4%-loss path, earlier versions differed from iperf3 by −48.5% / −52.5% (v0.10.2, recorded as
  a failure), −10.7% / −4.0% (v0.11.0) and +5.5% / +0.8% (v0.11.1).
- On that path v0.12.0 reported 4.0% loss while irtt reported 0.0%. For v0.11.1 the figures were 5.0%
  and 11.0%. The check accepts 0.5% to 15% and does not use the irtt value. Each tool sent about 100
  packets.
- Loss here came from **idle ICMP** probes. No published test checks the STUN probes, or loss under
  load, against a known loss rate.
- In the deep-FIFO profile, blip added 216.5 ms down but 11.1 ms up. The check uses only the larger
  direction, and there is no reference value for added delay.
- The 2.5 Gbps profile turns segmentation offload on; the slower ones turn it off.

### Stage 1, v0.12.0: blip against configured values

Download −0.45% to −0.06%, upload +0.02% to +1.0%, idle latency +0.2 to +1.2 ms, added delay within
1 ms of the configured value. All six profiles passed; limits are 6% to 8% for speed. The project
describes this stage as "±0.5%" ([dashboard L113][dash]). Some published M3 uploads fall outside that:
−4.5% (v0.11.0), +0.92% (v0.11.1) and +1.0% (v0.12.0).

### Stage 3, v0.12.0: public servers

| Tool | Download, Mbps | Upload, Mbps |
| --- | --- | --- |
| blip, to Cloudflare | 17,520 (+86.8% against Ookla) | 3,568 (−53.4%), 32.9% spread over two runs |
| Ookla CLI, to its nearest server | 9,379 | 7,652 |

The project states that the servers differ and that the comparison "reflects server-network
differences as much as client speed" ([dashboard L113–L116][dash]). These figures are therefore not
error measurements. On the same runner, v0.12.0 was 27.5% faster than v0.11.1 on download and 5.8%
slower on upload. The ledger's phrase "Stage 1+2 verified zero inflation" is added when both stages
pass ([L984][s3-gate]); the highest rate those stages emulated was 100 Mbps up to v0.11.1 and
2.5 Gbps in v0.12.0.

The dashboard also mentions a 9.6 Gbps result "within 0.1%" of Ookla on AWS runners
([L223][dash223]). Neither ledger version has an entry for it.

## Installing and running

- **Build:** the crate has no build script of its own ([Cargo.toml][cargo]). Dependencies include
  `ring` and bundled SQLite; their build scripts were not read.
- **Packages:** the npm package declares no install scripts and ships prebuilt binaries
  ([package.json][npm]). The Homebrew formula also installs a release binary ([generator][brew]).
- **Shell installer:** downloads the binary and `SHA256SUMS` from the same GitHub release and compares
  them ([L912–L940][inst]). By default it installs to `~/.local/bin`, adds a man page, may edit shell
  profiles and, on Linux, adds a desktop entry. On macOS it removes the quarantine attribute from the
  download. `--no-modify-path` and `--no-desktop` turn two of these off. It does not call `sudo`.
- **Privileges:** the measurement code asks for none. It starts system tools such as `ping`, `route`,
  `ifconfig` or `ip`. Only the stage 2 benchmark script needs root.
- **Files:** history, preferences, server lists and update state live in `~/.blip`
  ([README L571][r571]). `BLIP_HOME` moves the directory ([config.rs L102–L113][cfg]).

Public contacts found in the source:

| When | Host |
| --- | --- |
| Default test | `speed.cloudflare.com`, `stun.cloudflare.com:3478` (UDP) |
| Any public test server | `speed.cloudflare.com/meta`, or `ipinfo.io` if that fails; then possibly `1.1.1.1` or its IPv6 equivalent, and `api4.ipify.org` / `api6.ipify.org` ([L477–L648][e477], [L4604–L4650][e4604]) |
| Cloudflare returns 403 | `nbg1-speed.hetzner.com`, `postman-echo.com` ([L696–L713][e696]) |
| Interactive start, `--list-servers`, `--fastest` | `picogeeks.github.io` (or `raw.githubusercontent.com`) and `librespeed.org`, unless a cache under 24 hours old exists ([servers.rs L1485–L1590][sv1485]) |
| Interactive start, `--check-update` | GitHub releases ([tui.rs L2547–L2557][t2547]) |

The update check only notifies; no code that replaces the binary was found. In `--cli` mode, the
update hint reads a cached file and makes no request ([cli.rs L1866–L1870][c1866]). The README line
saying that network calls are limited to test endpoints and the update check ([L572][r572]) is
narrower than this table; other README sections describe the metadata and server-list requests.

## Running it in isolation

Use an address literal in a private range on both sides.

```bash
# Server
BLIP_HOME=/path/to/empty-dir \
  blip --serve --cli --json --bind 10.0.0.2:5210 --token "$TOKEN"

# Client
BLIP_HOME=/path/to/empty-dir BLIP_NO_UPDATE_CHECK=1 \
  blip --cli --json --no-save --no-update-check \
  --server http://10.0.0.2:5210 --server-kind blip --token "$TOKEN"
```

These commands were assembled from the source and have **not been run**.

**Server.** It binds, accepts and answers; no outgoing request was found in that path
([serve.rs L405–L439][srv405]). It writes no files. With `--lan` it finds its own address by
connecting a UDP socket to `1.1.1.1:80` without sending data ([L3012–L3029][e3012]); binding a
specific address skips this. Traffic is plain HTTP, so the token is readable on the network.

**Client.** What remains is HTTP and `ping` to the given server. The local-interface check also
connects a UDP socket to `1.1.1.1:80` without sending data ([L2833–L2841][e2833]). `--bufferbloat`
additionally pings the default gateway ([L1034–L1042][e1034]).

Conditions that bring public contacts back:

- **Starting the client without `--cli` or an output option such as `--json`.** The interactive client refreshes the server list in the
  background whatever the test server is ([tui.rs L2531–L2538][t2531]). `--no-update-check` stops only
  the GitHub check. `--offline` does not stop the refresh. The README's "works 100% offline/air-gapped"
  ([L519][r519]) covers the metadata lookup, not this request.
- **An address the code treats as public.** Private means loopback, RFC 1918, link-local, 100.64/10,
  IPv6 unique-local, and names such as `.local`, `.lan` or `.internal`
  ([servers.rs L639–L700][sv639]). Other DNS names count as public even if they resolve to a private
  address, and so does the 198.18.0.0/15 test range. The client then requests the metadata listed
  above.
- **Leaving out `--server`.** The default is Cloudflare, or a server from `config.json`.

Proxy environment variables do not appear to redirect the traffic: the HTTP library uses them only
with a feature ([ureq 2.12.1 agent.rs L267–L270][ureq]) that blip does not enable. To confirm all of
this, run both sides in network namespaces without a public route and capture packets.

In this mode there is no loss-under-load figure, and idle loss comes from ICMP.

## What remains unknown

- Observed behaviour: no run, packet capture or file-system trace was made.
- How often the body-byte fallbacks are used in practice, since the output does not say.
- Accuracy of STUN loss, of loss under load and of loaded latency on a physical link.
- Repeatability against iperf3, because each published profile is a single run.
- Whether other benchmark runs were made and not published. CI logs and artifacts were not opened.

**Not read:** most of the interactive UI (`tui.rs`), `export.rs`, `theme.rs` and the unit tests; the
scoring and app-rating code beyond the latency statistics; most of the stage 3 script and of the
installers; the release workflow beyond a search; dependencies, except the two ureq points above;
issues and pull requests; the published binaries.

[m13]: https://github.com/picogeeks/blip/blob/v0.12.0/docs/methodology.md?plain=1#L13
[m16]: https://github.com/picogeeks/blip/blob/v0.12.0/docs/methodology.md?plain=1#L16-L17
[m18]: https://github.com/picogeeks/blip/blob/v0.12.0/docs/methodology.md?plain=1#L18
[m32]: https://github.com/picogeeks/blip/blob/v0.12.0/docs/methodology.md?plain=1#L32
[m33]: https://github.com/picogeeks/blip/blob/v0.12.0/docs/methodology.md?plain=1#L33-L38
[m38]: https://github.com/picogeeks/blip/blob/v0.12.0/docs/methodology.md?plain=1#L38
[m101]: https://github.com/picogeeks/blip/blob/v0.12.0/docs/methodology.md?plain=1#L101
[e477]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L477-L648
[e696]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L696-L713
[e835]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L835-L954
[e856]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L856-L865
[e866]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L866-L873
[e979]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L979-L1005
[e1021]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L1021
[e1034]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L1034-L1042
[e1076]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L1076-L1083
[e1095]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L1095-L1103
[e1197]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L1197-L1204
[e1469]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L1469-L1474
[e1690]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L1690-L1692
[e1839]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L1839-L1859
[e2125]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L2125-L2144
[e2146]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L2146-L2153
[e2445]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L2445-L2477
[e2561]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L2561-L2597
[e2751]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L2751-L2769
[e2833]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L2833-L2841
[e3012]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L3012-L3029
[e3672]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L3672-L3690
[e3719]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L3719-L3740
[e3784]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L3784-L3834
[e3954]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L3954-L3966
[e4004]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L4004-L4006
[e4105]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L4105-L4117
[e4163]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L4163-L4185
[e4604]: https://github.com/picogeeks/blip/blob/v0.12.0/src/engine.rs#L4604-L4650
[b76]: https://github.com/picogeeks/blip/blob/v0.12.0/src/bufferbloat.rs#L76-L85
[c1372]: https://github.com/picogeeks/blip/blob/v0.12.0/src/cli.rs#L1372-L1409
[c1866]: https://github.com/picogeeks/blip/blob/v0.12.0/src/cli.rs#L1866-L1870
[cfg]: https://github.com/picogeeks/blip/blob/v0.12.0/src/config.rs#L102-L113
[srv405]: https://github.com/picogeeks/blip/blob/v0.12.0/src/serve.rs#L405-L439
[sv639]: https://github.com/picogeeks/blip/blob/v0.12.0/src/servers.rs#L639-L700
[sv1485]: https://github.com/picogeeks/blip/blob/v0.12.0/src/servers.rs#L1485-L1590
[t2531]: https://github.com/picogeeks/blip/blob/v0.12.0/src/tui.rs#L2531-L2538
[t2547]: https://github.com/picogeeks/blip/blob/v0.12.0/src/tui.rs#L2547-L2557
[r519]: https://github.com/picogeeks/blip/blob/v0.12.0/README.md?plain=1#L519
[r571]: https://github.com/picogeeks/blip/blob/v0.12.0/README.md?plain=1#L571
[r572]: https://github.com/picogeeks/blip/blob/v0.12.0/README.md?plain=1#L572
[cargo]: https://github.com/picogeeks/blip/blob/v0.12.0/Cargo.toml
[npm]: https://github.com/picogeeks/blip/blob/v0.12.0/npm/blip/package.json
[brew]: https://github.com/picogeeks/blip/blob/v0.12.0/packaging/homebrew/render_formula.sh
[inst]: https://github.com/picogeeks/blip/blob/v0.12.0/install.sh#L912-L940
[wf]: https://github.com/picogeeks/blip/blob/v0.12.0/.github/workflows/benchmark.yml
[s1]: https://github.com/picogeeks/blip/blob/v0.12.0/blip-bench/stage1_synthetic.py
[s2]: https://github.com/picogeeks/blip/blob/v0.12.0/blip-bench/stage2_netem.py
[s2-iperf]: https://github.com/picogeeks/blip/blob/v0.12.0/blip-bench/stage2_netem.py#L454-L466
[s3]: https://github.com/picogeeks/blip/blob/v0.12.0/blip-bench/stage3_field.py
[s3-gate]: https://github.com/picogeeks/blip/blob/v0.12.0/blip-bench/stage3_field.py#L984
[dash]: https://github.com/picogeeks/blip/blob/v0.12.0/docs/benchmarks/index.html#L113-L116
[dash223]: https://github.com/picogeeks/blip/blob/v0.12.0/docs/benchmarks/index.html#L223
[ledger-tag]: https://github.com/picogeeks/blip/blob/v0.12.0/benchmarks/public/releases.json
[ledger-main]: https://github.com/picogeeks/blip/blob/4f568e54fb88dc2202b149fb8ac235c3ce2c455a/benchmarks/public/releases.json
[page]: https://picogeeks.com/tools/blip/benchmarks/
[ureq]: https://github.com/algesten/ureq/blob/2.12.1/src/agent.rs#L267-L270
