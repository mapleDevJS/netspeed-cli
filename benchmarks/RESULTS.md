# Benchmark results

One published run: netspeed-cli v0.14.1 against `iperf3` on **loopback, on one macOS
host**, 2026-12-16 (UTC). Results are **specific to this environment** and are not a
general accuracy claim.

## Summary

**Correction (2026-12-16).** The first run below compared netspeed-cli at its default
of 4 streams with `iperf3` at its default of 1 stream, so it was **not like-for-like**.
This page now leads with two like-for-like runs (same number of connections for both
tools). It keeps the original run, labeled, so the flaw stays on record.

What the data shows, on loopback, one macOS host:

- **One stream each:** netspeed-cli's raw transport read **lower than `iperf3`** in both
  directions: **81.8 %** for download and **43.4 %** for upload (sustained against
  `iperf3` receiver-side goodput, median of 3 runs). Both are stable (spread 0.2 % to
  2.6 %), every run ended on its 30 s duration with high confidence. The upload gap is
  large.
- **Four streams each:** netspeed-cli read **higher** than `iperf3` (241.3 % download,
  146.9 % upload). This is **not** evidence that netspeed-cli is faster. `iperf3 -P 4`
  fell to about 35.6 to 35.9 Gbit/s on this loopback, far below its own single-stream
  throughput, so the ratio reflects `iperf3` degrading under parallel streams on this
  host, for a reason this run did not establish. Do not quote it as a win.
- **After the raw-upload change** (larger `UPLOAD` commands after the first, see
  [below](#after-the-raw-upload-change)): single-stream upload rose from 43.4 % to
  **75.6 %** of `iperf3` (47,798.3 to 83,210.4 Mbit/s). It still reads lower than
  `iperf3`. Download is unchanged (82.5 %), because the change does not touch it.
- Neither pairing supports saying netspeed-cli "matches `iperf3`". The single-stream
  upload gap is the finding to act on. Its cause is **not established** by the
  published data.

- Environment: [`ENVIRONMENT.md`](ENVIRONMENT.md)
- Raw data, in [`published/`](published/):
  - [`20261216T023707Z/`](published/20261216T023707Z/): one stream each, raw, 3 runs
  - [`20261216T024313Z/`](published/20261216T024313Z/): four streams each, raw, 3 runs
  - [`20261216T034937Z/`](published/20261216T034937Z/): one stream each, **after** the
    raw-upload change, 3 runs
  - [`20261216T035543Z/`](published/20261216T035543Z/): four streams each, **after** the
    raw-upload change, 3 runs
  - [`20261216T013659Z/`](published/20261216T013659Z/): original, default streams vs
    `iperf3 -P 1`, raw, 3 runs (**not like-for-like**)
  - [`20261216T014449Z/`](published/20261216T014449Z/): original, HTTP, 1 run
    (**not like-for-like**)
- Each directory contains the raw `iperf3` JSON, the raw netspeed-cli JSON, `run.log`
  (exact commands, UTC times, exit codes), `meta.json`, `summary.json` and `summary.md`.

## Corrected results: like-for-like stream counts

`--protocol raw`, 3 repetitions per direction, 30 s per phase, commit `23c190d` (clean
tree). Mbit/s from the raw JSON files; `iperf3` is the receiver-side
`end.sum_received.bits_per_second`. Spread is (max - min) / median.

### One stream each (`netspeed-cli --single`, `iperf3 -P 1`), run `20261216T023707Z`

| Direction | Tool / metric | Median | Min | Max | Spread |
|---|---|---|---|---|---|
| download | iperf3 | 121,097.3 | 120,576.2 | 121,314.2 | 0.6 % |
| download | netspeed-cli **sustained** | 99,068.4 | 98,902.9 | 99,090.0 | 0.2 % |
| download | netspeed-cli median | 98,585.3 | 98,469.3 | 98,661.8 | 0.2 % |
| download | netspeed-cli average | 98,312.8 | 98,310.3 | 98,428.6 | 0.1 % |
| download | netspeed-cli p90 | 99,148.3 | 98,998.2 | 99,200.8 | 0.2 % |
| download | netspeed-cli peak | 103,572.3 | 103,059.8 | 107,641.1 | 4.4 % |
| upload | iperf3 | 110,208.5 | 109,662.8 | 111,208.4 | 1.4 % |
| upload | netspeed-cli **sustained** | 47,798.3 | 46,881.3 | 48,040.7 | 2.4 % |
| upload | netspeed-cli median | 47,558.1 | 46,586.0 | 47,800.0 | 2.6 % |
| upload | netspeed-cli average | 47,644.2 | 46,616.6 | 47,757.9 | 2.4 % |
| upload | netspeed-cli p90 | 47,878.6 | 47,028.6 | 48,094.7 | 2.2 % |
| upload | netspeed-cli peak | 54,541.7 | 53,232.3 | 58,705.5 | 10.0 % |

### Four streams each (netspeed-cli default, `iperf3 -P 4`), run `20261216T024313Z`

| Direction | Tool / metric | Median | Min | Max | Spread |
|---|---|---|---|---|---|
| download | iperf3 | 35,864.8 | 35,728.4 | 35,908.9 | 0.5 % |
| download | netspeed-cli **sustained** | 86,550.0 | 86,533.1 | 87,188.6 | 0.8 % |
| download | netspeed-cli median | 82,265.1 | 82,117.4 | 82,687.7 | 0.7 % |
| download | netspeed-cli average | 82,561.0 | 82,533.2 | 82,925.2 | 0.5 % |
| download | netspeed-cli p90 | 87,891.0 | 87,811.2 | 88,298.1 | 0.6 % |
| download | netspeed-cli peak | 94,062.7 | 93,378.6 | 94,090.8 | 0.8 % |
| upload | iperf3 | 35,568.5 | 35,541.2 | 35,743.4 | 0.6 % |
| upload | netspeed-cli **sustained** | 52,250.5 | 51,736.0 | 52,382.3 | 1.2 % |
| upload | netspeed-cli median | 51,727.5 | 51,054.9 | 51,861.6 | 1.6 % |
| upload | netspeed-cli average | 51,785.0 | 51,112.4 | 51,907.4 | 1.5 % |
| upload | netspeed-cli p90 | 52,395.7 | 51,923.1 | 52,513.6 | 1.1 % |
| upload | netspeed-cli peak | 57,383.4 | 54,116.4 | 57,971.5 | 6.7 % |

### netspeed-cli metadata and ratios

All 6 runs in these two directories (12 direction measurements): `transport` `raw_tcp`,
`confidence` `high`, `termination_reason` `duration`, `sample_count` 599.

| Pairing | Direction | sustained vs iperf3 | median vs iperf3 | average vs iperf3 |
|---|---|---|---|---|
| 1 stream each | download | **81.8 %** | 81.4 % | 81.2 % |
| 1 stream each | upload | **43.4 %** | 43.2 % | 43.2 % |
| 4 streams each | download | 241.3 % | 229.4 % | 230.2 % |
| 4 streams each | upload | 146.9 % | 145.4 % | 145.6 % |

Per-run values (Mbit/s, run order 1, 2, 3 within each directory). netspeed-cli sustained,
1 stream: download 99,068.4 / 98,902.9 / 99,090.0, upload 46,881.3 / 48,040.7 / 47,798.3.
`iperf3`, 1 stream: download 120,576.2 / 121,097.3 / 121,314.2, upload 110,208.5 /
111,208.4 / 109,662.8. netspeed-cli sustained, 4 streams: download 86,533.1 / 86,550.0 /
87,188.6, upload 51,736.0 / 52,250.5 / 52,382.3. `iperf3 -P 4`: download 35,908.9 /
35,864.8 / 35,728.4, upload 35,568.5 / 35,541.2 / 35,743.4.

Two things to read carefully:

- **`iperf3` falls with more streams here, netspeed-cli does not.** `iperf3` went from
  121,097.3 (1 stream) to 35,864.8 (4 streams) on download and from 110,208.5 to
  35,568.5 on upload. netspeed-cli download went from 99,068.4 to 86,550.0 and upload
  rose from 47,798.3 to 52,250.5. Why `iperf3` collapses under `-P 4` on this loopback
  is not established by this data. It may be a property of this host's loopback or of
  how `iperf3` schedules parallel streams.
- **Stream count matters differently per tool and direction.** netspeed-cli's best
  download here is single-stream (99,068.4), its best upload is 4 streams (52,250.5).
  Quote a ratio only together with its stream count.

## After the raw-upload change

The first like-for-like runs showed single-stream upload at 43.4 % of `iperf3`. Each raw
`UPLOAD` command waits for the server's `OK`, and the client sent 512 KiB per command,
which leaves a fast link idle between round trips. The change (commit `a4a2129`) keeps
the first command on each stream at 512 KiB and sends 4 MiB per command after that. The
64 KiB write slice is unchanged. Nothing else in the client changed, and download is not
touched by it.

Same host, same commands and pairings as above, 3 repetitions, 30 s per phase, clean tree.
Values in Mbit/s. "Before" is the like-for-like run at `23c190d`; "after" is at `a4a2129`.

### One stream each, run `20261216T034937Z`

| Direction | Tool / metric | Median | Min | Max | Spread |
|---|---|---|---|---|---|
| download | iperf3 | 120,462.8 | 119,999.6 | 120,527.0 | 0.4 % |
| download | netspeed-cli **sustained** | 99,363.0 | 99,299.8 | 99,393.5 | 0.1 % |
| download | netspeed-cli median | 98,894.3 | 98,781.1 | 98,939.6 | 0.2 % |
| download | netspeed-cli average | 98,509.2 | 98,476.6 | 98,651.7 | 0.2 % |
| download | netspeed-cli p90 | 99,467.2 | 99,367.4 | 99,484.2 | 0.1 % |
| download | netspeed-cli peak | 103,149.5 | 103,075.4 | 105,526.4 | 2.4 % |
| upload | iperf3 | 110,120.8 | 108,171.9 | 110,933.7 | 2.5 % |
| upload | netspeed-cli **sustained** | 83,210.4 | 82,683.8 | 83,534.9 | 1.0 % |
| upload | netspeed-cli median | 82,684.8 | 81,984.3 | 82,686.4 | 0.8 % |
| upload | netspeed-cli average | 82,491.3 | 81,533.5 | 82,535.6 | 1.2 % |
| upload | netspeed-cli p90 | 83,285.5 | 82,785.1 | 83,691.7 | 1.1 % |
| upload | netspeed-cli peak | 88,942.6 | 88,126.9 | 90,162.3 | 2.3 % |

### Four streams each, run `20261216T035543Z`

| Direction | Tool / metric | Median | Min | Max | Spread |
|---|---|---|---|---|---|
| download | iperf3 | 35,618.2 | 35,549.2 | 35,831.1 | 0.8 % |
| download | netspeed-cli **sustained** | 87,067.8 | 86,848.6 | 87,155.4 | 0.4 % |
| download | netspeed-cli median | 82,817.9 | 82,598.6 | 83,190.7 | 0.7 % |
| download | netspeed-cli average | 83,139.7 | 82,907.9 | 83,435.7 | 0.6 % |
| download | netspeed-cli p90 | 88,442.1 | 87,894.5 | 88,540.6 | 0.7 % |
| download | netspeed-cli peak | 94,545.1 | 94,475.6 | 95,891.8 | 1.5 % |
| upload | iperf3 | 35,709.8 | 35,581.1 | 35,746.8 | 0.5 % |
| upload | netspeed-cli **sustained** | 65,335.0 | 65,321.6 | 65,452.8 | 0.2 % |
| upload | netspeed-cli median | 64,061.2 | 64,014.9 | 64,078.5 | 0.1 % |
| upload | netspeed-cli average | 64,066.8 | 64,052.7 | 64,115.7 | 0.1 % |
| upload | netspeed-cli p90 | 65,716.6 | 65,706.3 | 65,887.3 | 0.3 % |
| upload | netspeed-cli peak | 70,103.7 | 69,273.9 | 70,366.3 | 1.6 % |

All 6 runs: `transport` `raw_tcp`, `confidence` `high`, `termination_reason` `duration`.
`sample_count` was 599 in every direction except 4-stream upload, which was 597 in all
three runs (599 before the change).

### Before and after (netspeed-cli sustained, Mbit/s)

| Pairing | Direction | Before | After | Change | vs iperf3 before | vs iperf3 after |
|---|---|---|---|---|---|---|
| 1 stream | download | 99,068.4 | 99,363.0 | +0.3 % | 81.8 % | 82.5 % |
| 1 stream | upload | 47,798.3 | 83,210.4 | +74.1 % | 43.4 % | **75.6 %** |
| 4 streams | download | 86,550.0 | 87,067.8 | +0.6 % | 241.3 % | 244.4 % |
| 4 streams | upload | 52,250.5 | 65,335.0 | +25.0 % | 146.9 % | 183.0 % |

Median and average ratios agree with sustained within 1 point for single-stream upload
(median 75.1 %, average 74.9 %).

Per-run values in run order 1, 2, 3 (Mbit/s). netspeed-cli sustained, 1 stream: download
99,363.0 / 99,393.5 / 99,299.8, upload 83,210.4 / 83,534.9 / 82,683.8. `iperf3`, 1 stream:
download 120,462.8 / 119,999.6 / 120,527.0, upload 108,171.9 / 110,933.7 / 110,120.8.
netspeed-cli sustained, 4 streams: download 86,848.6 / 87,155.4 / 87,067.8, upload
65,321.6 / 65,335.0 / 65,452.8. `iperf3 -P 4`: download 35,831.1 / 35,549.2 / 35,618.2,
upload 35,709.8 / 35,581.1 / 35,746.8.

How to read this:

- **The upload gap shrank a lot and did not close.** Single-stream upload is now 75.6 % of
  `iperf3`, against 43.4 % before. That is a stable result (spread 1.0 %), well outside
  run-to-run noise, but still below the harness's 95 % tolerance.
- **Download is unchanged, as expected.** The +0.3 % and +0.6 % are within the spread of
  the runs, and the `iperf3` baseline itself moved by up to 0.5 % between sessions
  (single-stream download 121,097.3 before, 120,462.8 after). Treat small differences
  between the before and after sessions as noise.
- **The 4-stream ratios rose only because netspeed-cli rose.** `iperf3 -P 4` stayed near
  35.6 to 35.7 Gbit/s, so these ratios are still the `iperf3` effect described above and
  are not a netspeed-cli advantage.
- **Variance.** Single-stream upload spread is now 1.0 % for netspeed-cli against 2.5 % for
  `iperf3` (before: 2.4 % against 1.4 %). With three runs per set this is not a reliable
  ordering of the two tools.
- **What remains is unexplained.** The remaining single-stream upload gap (83,210.4 against
  110,120.8) is not attributed. The write slice, the per-command acknowledgement wait and
  the server side are all candidates; this data does not separate them.
- **Not tested against real servers.** This change was measured only against
  `bench_server` on loopback. Its effect on speedtest.net servers, and on links with real
  latency, has not been measured.

## Original run: default streams vs `iperf3 -P 1` (not like-for-like)

> **Superseded.** netspeed-cli used its default 4 streams and `iperf3` used 1, so these
> ratios (75.6 % download, 48.3 % upload) mix a stream-count difference into the
> comparison. They are kept unchanged because they were published first, and they
> describe what a user gets running both tools with defaults on this host. Use the
> corrected section above for any like-for-like statement.


Raw transport, 3 repetitions per direction, 30 s per phase, `--protocol raw`
(commit `5020e88`, clean tree), netspeed-cli default streams (4), `iperf3` default (1). Values in Mbit/s from the raw JSON files; `iperf3` is the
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

Same host, same command with `--protocol http` (default 4 streams against `iperf3 -P 1`,
so **not like-for-like**, like the original run), **one repetition only** (so no spread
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

Every unfavorable observation from these runs:

1. **Single stream, like-for-like: lower than `iperf3` in both directions.** Before the
   upload change: download 81.8 %, upload **43.4 %** (sustained against `iperf3`
   receiver-side, median of 3). After it: download 82.5 %, upload **75.6 %**
   (83,210.4 against 110,120.8 Mbit/s). All are below the harness's 95 % tolerance;
   the harness's own finding is "netspeed-cli UNDERPERFORMS here" for both directions
   in both sessions. The download gap is unchanged and not yet investigated.
2. **Higher variance than `iperf3` on single-stream upload, before the change.**
   netspeed-cli sustained spread 2.4 % (median 2.6 %, average 2.4 %) against 1.4 % for
   `iperf3`. After the change it was 1.0 % against 2.5 %, so this finding did not
   reproduce; with 3 runs per set neither ordering is reliable. Peak was noisier in
   the earlier run (10.0 %) and is a single-sample statistic that should not be quoted
   as a speed.
3. **Original run, default streams: 75.6 % (download) and 48.3 % (upload) of
   `iperf3 -P 1`.** Not like-for-like (see above), but it is what the two tools'
   defaults produce on this host. HTTP, one run: 67.6 % and 74.7 %.
4. **Raw upload is much slower than HTTP upload** in the original run (50,873.0 against
   78,824.1 Mbit/s; HTTP is one run). The cause is unknown. A single-stream HTTP run
   was not made, so this was not re-checked like-for-like.
5. **Upload peak was noisy** in the earlier raw run sets (6.7 % to 10.0 % spread against
   0.4 % to 2.6 % for the other upload metrics). After the upload change it was 1.6 % to
   2.3 %.

What the data does **not** show:

- **The fixture is not the cause of the single-stream download gap.** The same
  `bench_server` carried 99,068.4 Mbit/s of netspeed-cli download on one connection, so
  a fixture ceiling below that is ruled out for download. For **upload** the data does
  not say whether the client or the fixture limits it; the earlier suggestion that the
  fixture was the likely limit is **withdrawn** as unsupported.
- **The upload gap was largely a client-side command-size effect.** Larger `UPLOAD`
  commands raised single-stream upload from 47,798.3 to 83,210.4 Mbit/s on the same
  `bench_server` (see [above](#after-the-raw-upload-change)), so the earlier suspicion
  that the fixture limited upload is not supported. Whether the write slice or the
  acknowledgement wait explains the rest of the gap was not tested with published data.

Observed and **not** a problem in these runs:

- **Safety timeout hit:** no. All 9 raw netspeed-cli runs (18 direction measurements) ended
  on `duration`.
- **Low confidence:** no. All 18 direction measurements reported `high`.
- **Raw TCP connection failure:** none. (The server was local, so this says nothing
  about firewalls on other links.)
- **Sustained above the average:** yes, by about 0.3 % to 4.8 %, as the methodology
  describes. In the 4-stream pairing netspeed-cli read above `iperf3`, which is the
  `iperf3 -P 4` effect described above, not a netspeed-cli advantage.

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
- **Loopback is not a network.** There is no latency, loss, NIC or switch. 35 to
  121 Gbit/s are software-stack numbers; they say nothing about a 1 GbE or WAN line.
- **Different protocols.** `iperf3` measures raw TCP goodput. netspeed-cli measures
  through its Speedtest-style protocol (here against `bench_server`, **not**
  speedtest.net), so the tools do different work per byte even on `--protocol raw`.
- **Background load.** The client, both servers and an active desktop session shared the
  CPU, and Spotlight indexing was seen running around the time (see
  [`ENVIRONMENT.md`](ENVIRONMENT.md#uncontrolled-factors)). The effect is unquantified.
  Both tools' low spread (under 1 %) suggests it was small, which is not proof.
- **Time of day.** Six windows between 01:36 and 04:01 UTC on one day. Not repeated at
  other times.
- **Sample size.** 3 repetitions for each raw pairing, **1** for HTTP.
- **Stream count.** The 4-stream pairing is dominated by `iperf3`'s behavior under
  `-P 4` on this host, which was not investigated. Only the single-stream pairing is a
  clean tool-to-tool comparison.
- **Fixture, not production server.** `bench_server` validates the client's measurement
  and transport against a known reference, and nothing about speedtest.net servers.
- **No published profiling.** The causes of the gaps are open questions; informal
  profiling was done but is not part of the committed data.

## Reproduction

```sh
# Like-for-like, one stream each (starts iperf3 -s and bench_server). About 7 minutes.
NS_SINGLE=1 IPERF_STREAMS=1 RUNS=3 DURATION=30 \
  LINK_DESC="loopback (lo0), same host, macOS; not a WAN test; single stream each (netspeed-cli --single, iperf3 -P 1)" \
  benchmarks/run.sh

# Like-for-like, four streams each (netspeed-cli default is 4)
IPERF_STREAMS=4 RUNS=3 DURATION=30 \
  LINK_DESC="loopback (lo0), same host, macOS; not a WAN test; 4 streams each (netspeed-cli default, iperf3 -P 4)" \
  benchmarks/run.sh

# Original (not like-for-like) run: defaults on both sides
LINK_DESC="loopback (lo0), same host, macOS; not a WAN test" RUNS=3 DURATION=30 \
  benchmarks/run.sh

# HTTP transport, 1 repetition (defaults on both sides)
NS_PROTOCOL=http RUNS=1 DURATION=30 BUILD=0 \
  LINK_DESC="loopback (lo0), same host, macOS; not a WAN test; HTTP transport, 1 repetition" \
  benchmarks/run.sh

# Regenerate any summary from the committed raw files
python3 benchmarks/compare.py benchmarks/published/<run directory>
```

Requires `iperf3` 3.x (published runs: 3.22.1), a Rust toolchain, `python3` 3.9+ and
`bash`. Output goes to `benchmarks/results/<UTC timestamp>/` (git-ignored); the four
published runs were copied unchanged to `benchmarks/published/`. The original two were
run at commit `5020e88` and the corrected two at `23c190d`; the only difference is the
`NS_SINGLE`/`IPERF_STREAMS` options in `run.sh`. Every number above comes from
`summary.json` or the raw JSON files in those directories. Nothing was edited by hand.

## Standing caveats

- The default `--protocol http` and the default 256 MiB cap are **not** what the
  headline suite measures (it uses `--protocol raw --duration`).
- `bench_server` can limit throughput at very high speeds; that would lower
  netspeed-cli's number and not iperf3's.
- One link, one time. Repeat on other links and at other times before generalizing.
