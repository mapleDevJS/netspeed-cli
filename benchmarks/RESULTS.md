# Benchmark results

Published runs of netspeed-cli v0.14.1 on **one macOS host**, 2026-12-16 (UTC): against
`iperf3` on **loopback**, plus one before/after check against a **real speedtest.net
server**. Results are **specific to this environment** and are not a general accuracy
claim.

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
- **Real server (WAN):** the upload change also helped against a public speedtest.net
  server. Raw upload **average** rose from 449.7 to 1,038.6 Mbit/s (default streams) and
  from 130.8 to 700.0 Mbit/s (`--single`), with download unchanged. But `sustained`
  upload on that server reads 1.6 to 1.85 times the average with default streams, so
  **quote the average or median for raw upload**, not `sustained`. Three more servers
  show the same, and show download reading 1.25 to 1.64 times its average on all three,
  so this is not specific to upload; see [the four-server check](#four-server-check) and
  [the section](#real-server-check-before-and-after-the-raw-upload-change).
- **Real server (WAN):** a 4 MiB raw download command (instead of 1 MiB) raised
  single-stream download average by 39 to 78 % on all four servers, and default-stream
  download by 6 to 21 %. Upload did not move. See the
  [download chunk check](#download-chunk-size-check).

- **Raw TCP connect outside the window:** with the connection handshake delayed by 150 or
  400 ms, the 0.14.1-style window lost about 4 % and 9 % of the average, and the fix lost
  under 1 %. On loopback the fix cannot be told apart from noise. See
  [the delayed-handshake check](#raw-tcp-connect-outside-the-measurement-window).

- Environment: [`ENVIRONMENT.md`](ENVIRONMENT.md)
- Raw data, in [`published/`](published/):
  - [`20261216T204000Z/`](published/20261216T204000Z/): **delayed-handshake check**,
    `develop` vs the connect-outside-window fix, 5 runs per cell; see
    [the section](#raw-tcp-connect-outside-the-measurement-window)
  - [`20261216T201505Z/`](published/20261216T201505Z/) and
    [`20261216T202154Z/`](published/20261216T202154Z/): one stream each, `develop` and the
    fix; [`20261216T202755Z/`](published/20261216T202755Z/) and
    [`20261216T203356Z/`](published/20261216T203356Z/): four streams each. **Inconclusive**
    (see the same section)
  - [`20261216T023707Z/`](published/20261216T023707Z/): one stream each, raw, 3 runs
  - [`20261216T024313Z/`](published/20261216T024313Z/): four streams each, raw, 3 runs
  - [`20261216T034937Z/`](published/20261216T034937Z/): one stream each, **after** the
    raw-upload change, 3 runs
  - [`20261216T035543Z/`](published/20261216T035543Z/): four streams each, **after** the
    raw-upload change, 3 runs
  - [`20261216T113808Z/`](published/20261216T113808Z/): **real server** (speedtest.net
    ID 46810), before and after the raw-upload change, 4 runs per cell, no `iperf3`;
    client IP and location redacted
  - [`20261216T143855Z/`](published/20261216T143855Z/), [`20261216T144316Z/`](published/20261216T144316Z/),
    [`20261216T144754Z/`](published/20261216T144754Z/): **three more real servers**
    (46145, 77251, 46699), same method, 3 runs per cell; see the
    [four-server check](#four-server-check)
  - [`20261216T153344Z/`](published/20261216T153344Z/) (46145),
    [`20261216T153804Z/`](published/20261216T153804Z/) (77251),
    [`20261216T154241Z/`](published/20261216T154241Z/) (46699),
    [`20261216T154719Z/`](published/20261216T154719Z/) (46810): **download chunk size**,
    1 MiB vs 4 MiB on the same four real servers, 3 runs per cell; see the
    [download chunk check](#download-chunk-size-check)
  - [`20261216T013659Z/`](published/20261216T013659Z/): original, default streams vs
    `iperf3 -P 1`, raw, 3 runs (**not like-for-like**)
  - [`20261216T014449Z/`](published/20261216T014449Z/): original, HTTP, 1 run
    (**not like-for-like**)
- Each loopback directory contains the raw `iperf3` JSON, the raw netspeed-cli JSON,
  `run.log` (exact commands, UTC times, exit codes), `meta.json`, `summary.json` and
  `summary.md`. The real-server directory has the same, without `iperf3`, plus the
  `run-real.sh` that ran it and the `summarize.py` that produced the summary.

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
- **Real server:** the same change was also measured once against a public speedtest.net
  server. See [the next section](#real-server-check-before-and-after-the-raw-upload-change).

## Real-server check: before and after the raw-upload change

Run `20261216T113808Z`. This is **not** a comparison with `iperf3` or Ookla. It asks one
question: does the raw-upload change help against a real speedtest.net server over a WAN
path, and does the measurement stay trustworthy? There is no `iperf3` reference here, so
nothing below says how close netspeed-cli is to the line rate.

- **Server:** Rogers, Markham, ON (ID 46810, `stmarkham.rogers.com:8080`), reported
  distance 5.08 km, ping 6.9 to 10.1 ms. One server, chosen as the nearest in `--list`.
- **Builds:** "before" is `bbceaa3` (512 KiB `UPLOAD` commands), "after" is `6769639`
  (512 KiB first command, 4 MiB after). Same host as above, same 0.14.1 version string.
- **Method:** `--protocol raw --duration 10s --no-history`, 4 repetitions per cell, for
  default streams (4) and `--single`. The two builds alternated, and which one went first
  flipped every repetition, so drift over the 6 minutes hits both. UTC 11:38:08 to
  11:43:56 on 2026-12-16. All 16 runs exited 0, ended on `duration`, and reported
  `high` confidence. Raw TCP on port 8080 connected every time.
- **Redaction:** `client_ip` and `client_location` were replaced with `"REDACTED"` in
  every JSON file. Nothing else in the data was changed (see `meta.json`).

Values in Mbit/s, median of 4 runs, with min to max in brackets. The summary is generated
by [`summarize.py`](published/20261216T113808Z/summarize.py) from the raw files.

### Default streams (4)

| Direction | Metric | Before | After | After / before |
|---|---|---|---|---|
| download | average | 1,147.5 (1,133.9 to 1,203.6) | 1,204.0 (1,166.9 to 1,218.6) | 104.9 % |
| download | sustained | 1,294.1 (1,293.4 to 1,295.2) | 1,294.6 (1,287.5 to 1,359.2) | 100.0 % |
| download | median | 1,220.5 (1,175.6 to 1,234.2) | 1,237.0 (1,232.6 to 1,255.2) | 101.3 % |
| upload | average | 449.7 (428.2 to 479.3) | 1,038.6 (1,028.2 to 1,067.1) | **230.9 %** |
| upload | sustained | 559.4 (540.7 to 589.1) | 1,741.8 (1,667.8 to 1,973.0) | 311.3 % |
| upload | median | 473.3 (428.4 to 492.1) | 1,028.6 (994.5 to 1,051.8) | 217.3 % |

### One stream (`--single`)

| Direction | Metric | Before | After | After / before |
|---|---|---|---|---|
| download | average | 561.5 (560.1 to 564.4) | 558.1 (553.5 to 561.9) | 99.4 % |
| download | sustained | 625.4 (618.4 to 653.0) | 622.5 (613.5 to 635.0) | 99.5 % |
| download | median | 589.2 (586.4 to 589.8) | 588.2 (584.7 to 589.4) | 99.8 % |
| upload | average | 130.8 (125.4 to 151.0) | 700.0 (497.0 to 735.2) | **535.0 %** |
| upload | sustained | 165.0 (160.6 to 226.2) | 939.5 (642.3 to 1,062.1) | 569.4 % |
| upload | median | 148.4 (146.7 to 155.8) | 674.8 (559.5 to 695.8) | 454.6 % |

### What this shows

- **The change helps against a real server.** Upload average rose from 449.7 to
  1,038.6 Mbit/s with default streams, and from 130.8 to 700.0 Mbit/s with one stream. The
  runs do not overlap in either case. Download, which the change does not touch, is flat
  (99.4 % to 104.9 % on the average, with overlapping ranges), so the server and path did
  not drift between the two builds.
- **Single-stream "after" upload is unstable.** Its average ranged from 497.0 to
  735.2 Mbit/s over 4 runs (run 3 was the low one). Four runs cannot say whether that is
  the path, the server or the client.
- **The cause is not isolated.** The upload gain is consistent with fewer
  wait-for-`OK` stalls, but the numbers do not prove that. With one stream, one 512 KiB
  command per 130.8 Mbit/s is a 32 ms cycle on a path with about 7 ms ping, so a plain
  round trip does not explain the old figure by itself.

### Caveat: sustained overstates bursty upload

(The rich dashboard now prints a note with the average when a raw upload reads at least
1.3 times its average. The figures below are from before that note existed.)

**For raw upload after this change, quote the average or the median, not `sustained`.**
Under methodology 1.0.0, which produced every figure on this page, `sustained` was the
90th percentile of the samples left after trimming the bottom 30 % and top 10 %.
Methodology 2.0.0 takes the median of that band instead (see
[`METHODOLOGY.md`](../docs/METHODOLOGY.md) and issue #135). It is above the average
whenever samples vary, and the spread grew with the change:

| Build | Direction | Sample CV per run | Sustained / average per run |
|---|---|---|---|
| before, default | download | 0.17, 0.17, 0.15, 0.21 | 1.14, 1.12, 1.07, 1.14 |
| before, default | upload | 0.25, 0.24, 0.25, 0.23 | 1.26, 1.23, 1.26, 1.23 |
| after, default | download | 0.16, 0.16, 0.12, 0.21 | 1.08, 1.12, 1.06, 1.11 |
| after, default | upload | 0.63, 0.59, 0.68, 0.59 | **1.73, 1.60, 1.85, 1.64** |
| before, single | upload | 0.34, 0.38, 0.34, 0.31 | 1.28, 1.50, 1.24, 1.28 |
| after, single | upload | 0.32, 0.33, 0.32, 0.32 | 1.36, 1.44, 1.29, 1.33 |

- **Observed:** with default streams the "after" upload samples alternate between more
  than 2 Gbit/s and nearly zero in adjacent 50 ms windows (for example 2,312, 141, 1,848,
  661, 1,906, 570 Mbit/s in the first run's `upload_samples`). The highest single sample
  per run was 2,513.9 to 2,673.4 Mbit/s, against 1,407.0 to 1,555.6 Mbit/s for download.
  The four per-run averages agree with each other (1,028.2 to 1,067.1 Mbit/s), but the
  per-window values do not.
- **Not established:** why. One candidate is that a 4 MiB command fits in the kernel send
  buffer, so bytes are counted as sent when `write` returns and the client then idles
  until the `OK` arrives. This was **not** confirmed (no socket-buffer measurement). It is
  also **not** known whether the uplink can carry the 1.7 to 2.0 Gbit/s the sustained
  figure implies.
- **Confidence does not warn about this.** All 16 runs say `high`, including those with a
  CV of 0.59 to 0.68, because the rule only checks for at least 10 samples and no byte
  cap. It does not look at variance.
- **The loopback results are not affected:** there, sustained is within 1 % of the average
  and the CV is 0.01 to 0.03, in every published run.

### Limits of this check

One server, one 6 minute window, 4 repetitions, 10 s phases (the loopback runs used 30 s).
The WAN path and the server are not controlled, and the type of the host's uplink was not
characterised. HTTP was not tested. A different server, or a different time of day, can
move every number here.

### Four-server check

The same before/after method on three more speedtest.net servers, one session
(2026-12-16 14:38 to 14:52 UTC), 3 repetitions per cell, default streams and `--single`,
"after" is `develop` at `afa80a3`. Runs `20261216T143855Z` (46145), `20261216T144316Z`
(77251) and `20261216T144754Z` (46699), plus the first server above. All 36 new runs
exited 0, ended on `duration` and reported `high`. Same redaction as above.

| Server (ping median) | Upload average before to after, default; `--single` (Mbit/s) | Upload sustained / average, after builds | Download sustained / average, all builds | Download CV |
|---|---|---|---|---|
| 46810 Rogers, Markham (7 ms) | 450 to 1,039; 131 to 700 | 1.29 to 1.85 | 1.06 to 1.17 | 0.12 to 0.21 |
| 46145 Rogers, Richmond Hill (8 ms) | 383 to 787; 118 to 544 | 1.73 to 2.00 | 1.25 to 1.37 | 0.36 to 0.42 |
| 77251 TechMinds, Richmond Hill (38 ms) | 146 to 228; 22 to 22 | 1.21 to 1.93 | 1.32 to 1.64 | 0.45 to 0.55 |
| 46699 Netcrawler, Markham (66 ms) | 189 to 620; 51 to 225 | 1.89 to 2.84 | 1.32 to 1.54 | 0.42 to 0.50 |
- **The upload gain reproduces on three of four servers.** Default streams gain 1.6 to
  3.3 times and `--single` 4.4 to 5.3 times on three servers. TechMinds (38 ms) gained
  1.6 times with default streams (average 174 to 305 Mbit/s across runs, so noisy) and
  nothing with `--single` (22 Mbit/s before and after).
- **The burstiness is not specific to the new command size.** The old build already read
  1.4 to 2.0 times its average for upload on the three further servers. The change raises
  it for default streams (for example 1.49 to 1.52, then 1.79 to 2.00 on 46145).
  Single-stream upload on Netcrawler after the change is the extreme: 2.42 to 2.84, CV
  0.92 to 1.06.
- **Download is bursty on three of four servers** (1.25 to 1.64 times, CV 0.36 to 0.55).
  The first server was the unusually smooth one, so "download about 1.1" described that
  server only.
- **No variance threshold separates the cases.** Download CV spans 0.12 to 0.55 and
  upload CV 0.23 to 1.34, so a `confidence` cutoff on variance would either flag ordinary
  download or miss most uploads. No change to `confidence` is proposed (see #135).
- **Limits:** one session of about 30 minutes, 3 repetitions per cell, third-party
  servers whose load was not visible, no repeat at other times of day.

Per-run values are in each run's `summary.md` and `summary.json`; the table is built from
those files.

### Download chunk size check

The loopback grid showed single-stream download rising from 98.6 to 138.1 Gbit/s as the
raw `DOWNLOAD` command grew from 1 to 8 MiB. This checks whether that carries over to real
servers, where single-stream download sat at roughly 200 to 625 Mbit/s and looked like a
per-connection ceiling. The same four servers, one session (2026-12-16 15:33 to 15:51
UTC), 10 s phases, 3 repetitions per cell, default streams and `--single`, the two builds
interleaved with the order alternating each repetition. "Before" is `develop` at `4227d68`
(1 MiB per command); "after" is the same source with `RAW_DOWNLOAD_CHUNK` set to 4 MiB,
which is the whole of the change in PR #139. Only 4 MiB was tried. Runs
`20261216T153344Z` (46145), `20261216T153804Z` (77251), `20261216T154241Z` (46699) and
`20261216T154719Z` (46810). All 48 runs exited 0, ended on `duration` and reported
`high`. Same redaction as above.

Download **average**, median of 3 runs (min to max), Mbit/s:

| Server | Default streams, before to after | `--single`, before to after |
|---|---|---|
| 46810 Rogers, Markham | 871 (868 to 871) to 980 (961 to 1,034), +13 % | 466 (464 to 469) to 646 (646 to 691), +39 % |
| 46145 Rogers, Richmond Hill | 969 (954 to 996) to 1,027 (994 to 1,071), +6 % | 454 (440 to 481) to 809 (693 to 839), +78 % |
| 77251 TechMinds, Richmond Hill | 474 (456 to 509) to 574 (522 to 577), +21 % | 198 (192 to 201) to 337 (335 to 344), +70 % |
| 46699 Netcrawler, Markham | 502 (466 to 519) to 552 (467 to 592), +10 % | 205 (203 to 205) to 356 (314 to 371), +74 % |

- **Single stream: the gain is clear on all four servers.** The after range sits entirely
  above the before range on every one. `sustained` and p90 rose by about 50 to 100 %
  (for example 274 to 523 and 283 to 563 Mbit/s on 77251).
- **Default streams: the gain is smaller and not always separated.** The ranges
  overlap on 46145 (+6 %) and 46699 (+10 %), so those two are weak evidence on their own.
  All four medians moved the same way.
- **The loopback gain did transfer.** A per-connection ceiling did not hide it; each
  request round trip was costing real throughput on a 7 to 66 ms path.
- **Upload did not change**, as expected: the constant only affects download. Upload
  averages stayed inside run-to-run noise on every server. One cell is wider than the
  rest: Netcrawler `--single` upload after the change ranged 61 to 238 Mbit/s against 238
  to 272 before. That code path is untouched here, so this reads as path noise, but it
  was not re-run.
- **Slow links are not at risk.** Download reads are deadline-bounded and counted as they
  arrive, so a long command never has to finish; no smaller first command is needed
  (unlike upload, see PR #133).
- **Limits:** one session of about 18 minutes, 3 repetitions per cell, 4 MiB only (8 MiB
  and larger were not tried on real servers), third-party servers whose load was not
  visible, WAN link not characterised, no repeat at other times of day. The "after"
  binary was built from a scratch patch of `4227d68`, not from the PR #139 commit
  `1def82b` itself (the diff is identical).

Per-run values are in each run's `summary.md` and `summary.json`; the table is built from
those files.

## Raw TCP connect outside the measurement window

Before this change each raw TCP measurement stream connected and handshook **inside** the
measured window and inside the phase deadline (see
[`docs/METHODOLOGY.md`](../docs/METHODOLOGY.md#download-and-upload)). The change opens
the connections first, then starts the clock and deadline.

### Loopback runs: inconclusive

`develop` at `fe0e742` against the fix at `804f304`, same host as above, raw, 30 s,
3 runs, one stream and four streams, interleaved by configuration (runs
`20261216T201505Z`, `20261216T202154Z`, `20261216T202755Z`, `20261216T203356Z`; all ended on
`duration` with `high` confidence, clean trees). They **cannot separate the fix from noise**:
a loopback handshake takes microseconds in a 30 s window.

| Configuration | `develop`, average (Mbit/s) | Fix, average (Mbit/s) |
|---|---|---|
| One stream, download | 84,031 (71,806 to 118,249) | 118,696 (118,426 to 125,756) |
| One stream, upload | 67,272 (53,875 to 77,877) | 80,862 (78,021 to 81,207) |
| Four streams, download | 94,246 (93,728 to 96,545) | 94,263 (92,669 to 94,352) |
| Four streams, upload | 64,165 (62,016 to 68,689) | 64,396 (64,315 to 64,569) |

Median of 3 (min to max). In the one-stream `develop` run, `iperf3` itself ranged 77,483 to
93,027 Mbit/s (download) and 51,206 to 96,272 (upload), so that baseline was disturbed and
the apparent gain is not attributable to the fix. The four-stream averages agree to 0.4 %.
`iperf3` ratios are omitted: `iperf3 -P 4` fell to about 35 Gbit/s on this host, as in the
earlier four-stream runs.

### Delayed handshake: the effect shows

To make handshake time visible, a small proxy
([`delay_check.py`](published/20261216T204000Z/delay_check.py)) sits in front of
`bench_server` and holds the first server reply on every connection (the `HELLO`) by
150 ms or 400 ms. Both builds ran against it, interleaved with the order alternating each
repetition: raw, `--single`, `--duration 5s`, 5 repetitions per cell (30 runs, run
`20261216T204000Z`). Each build is compared with **itself** at no delay, so the proxy's
own throughput limit (about 33 Gbit/s here) cancels out. All 30 runs ended on `duration`
and had 96 to 99 samples.

Average, median of 5 (Mbit/s), then the ratio to the same build at 0 ms and the min to max
ratio:

| Handshake delay | `develop` download | Fix download | `develop` upload | Fix upload |
|---|---|---|---|---|
| 0 ms | 33,352 | 33,238 | 31,861 | 31,897 |
| 150 ms | 31,943: 0.958 (0.954 to 0.960) | 32,941: 0.991 (0.986 to 0.993) | 30,653: 0.962 (0.961 to 0.964) | 31,627: 0.992 (0.987 to 0.996) |
| 400 ms | 30,335: 0.910 (0.907 to 0.912) | 32,992: 0.993 (0.988 to 0.998) | 29,097: 0.913 (0.875 to 0.915) | 31,681: 0.993 (0.983 to 1.004) |

- `develop` loses roughly the delay as a share of the window: 150 ms of a 5 s window
  predicts 3 %, 400 ms predicts 8 %; it measured about 4 % and 9 %. The ranges do not overlap
  with the fix at either delay.
- The fix stays within about 1 % of its own no-delay value. The 0.7 to 0.9 % residual is within
  the run-to-run noise: single runs at no delay already deviate from 1.000 by up to 1.4 %.
- At no delay the two builds agree (33,352 against 33,238 Mbit/s download).

### Limits

The delay is synthetic: a user-space proxy, not a real high-latency path. Single stream
only, one macOS host (Apple M2 Max), one 5 s phase length (the effect shrinks as the window
grows), 5 repetitions. Absolute throughput is set by the proxy and means nothing. Real
servers were not re-run, so the size of the effect on a real path is not measured. Paths in
`delay_check.py` and the run logs were redacted to `~/`.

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
6. **Real server: `sustained` raw upload overstates the average after the upload
   change.** On the first server, 1.60 to 1.85 times the average with default streams
   (CV 0.59 to 0.68), against 1.23 to 1.26 times before the change. Confidence still
   reads `high`. The loopback runs show no such effect. On three further servers
   sustained read 1.2 to 2.8 times the average for upload (before the change too) and
   1.25 to 1.64 for download ([four-server check](#four-server-check)), so this is how
   `sustained` behaves on ordinary real links, not only on upload. It is not fixed, and
   the cause of the burstiness is not established.
7. **Real server: single-stream upload after the change varied from 497.0 to
   735.2 Mbit/s (average) over 4 runs**, a 34 % spread, against 125.4 to 151.0 before.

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
- **Fixture, not production server.** The loopback runs use `bench_server`, which
  validates the client's measurement and transport against a known reference, and says
  nothing about speedtest.net servers. The one real-server check
  ([above](#real-server-check-before-and-after-the-raw-upload-change)) used a single
  server for 6 minutes and has no `iperf3` reference.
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

# Real-server before/after (not run.sh): build the two commits, then run the script
# that produced run 20261216T113808Z (OLD and NEW are the two binaries, SERVER is the id
# from `netspeed-cli --list`; the raw protocol needs unrestricted outbound TCP on 8080).
OLD=/path/to/bbceaa3/netspeed-cli NEW=/path/to/6769639/netspeed-cli SERVER=46810 \
  REPS=4 DUR=10s S=/some/output/dir \
  benchmarks/published/20261216T113808Z/run-real.sh   # writes $S/raw/
python3 -I benchmarks/published/20261216T113808Z/summarize.py <directory with the JSON>

# Regenerate any loopback summary from the committed raw files
python3 benchmarks/compare.py benchmarks/published/<run directory>
```

Requires `iperf3` 3.x (published runs: 3.22.1), a Rust toolchain, `python3` 3.9+ and
`bash`. Output goes to `benchmarks/results/<UTC timestamp>/` (git-ignored); the six
published loopback runs were copied unchanged to `benchmarks/published/`. The original two were
run at commit `5020e88` and the corrected two at `23c190d`; the only difference is the
`NS_SINGLE`/`IPERF_STREAMS` options in `run.sh`. Every number above comes from
`summary.json` or the raw JSON files in those directories. Nothing was edited by hand.

## Standing caveats

- The default `--protocol http` and the default 256 MiB cap are **not** what the
  headline suite measures (it uses `--protocol raw --duration`).
- `bench_server` can limit throughput at very high speeds; that would lower
  netspeed-cli's number and not iperf3's.
- One link, one time. Repeat on other links and at other times before generalizing.

## Probe over a real link (`--probe-url`)

Run `20261219T054711Z`, netspeed-cli 0.18.0 (`91d4686`, tree clean: yes), netspeed-probe
0.1.0 (api 1). Emitted `methodology_version`: **`2.0.0`**
([methodology](../docs/METHODOLOGY.md); the documented version is 2.0.0). Raw data:
[`data/probe/20261219T054711Z/`](data/probe/20261219T054711Z/) (addresses, hostnames and
the local username redacted with `redact_run.py`).

This is a quantitative benchmark of one link on one occasion. It is not a general
accuracy claim, not a speedtest.net comparison, and not evidence of equivalence with
`iperf3` or Ookla.

### Setup

| Item | Value |
|---|---|
| Link | Home Wi-Fi, one network, two floors of a townhouse. No wired path. Client Mac Studio: 802.11ax, 6 GHz ch 37, 160 MHz, -50 dBm, 1729 Mbit/s negotiated. Probe iMac: 802.11ac, 5 GHz ch 157, 80 MHz, -56 dBm, 975 Mbit/s negotiated (iMac figures read while the run was in progress, not recorded by the script; `meta.json` has `link_speed_mbps: unknown`). |
| Client / Probe host roles | Mac Studio, Apple M2 Max, macOS (Darwin 27.2.0, arm64) / iMac (CPU and OS not recorded) |
| NIC, MTU, shaping | client `en1`, MTU 1500, none recorded |
| Probe flags | `--listen <iMac LAN address>:8787 --allow-non-loopback --max-total-bytes 64GiB` (default `--max-request-bytes` 32 MiB, `max_connections` 8) |
| Client flags | `netspeed-cli --probe-url http://HOST-1:8787 --duration 30s --single --unlimited-bytes true --format json --no-history` |
| Streams | netspeed-cli 1 (`--single`), iperf3 1 (`-P 1`) |
| Phase duration, byte caps | 30 s; client unlimited; Probe 64 GiB total, 32 MiB per request |
| Test order, repetitions | iperf3 download, Probe, iperf3 upload, interleaved; 3 runs |
| Background load | Other household devices not controlled or measured. Both Macs otherwise idle; an SSH session to the iMac was open and idle. |
| Units | Mbit/s (decimal, 1,000,000 bit/s) |

### Results

Median of 3 runs; min to max; spread = (max - min) / median. Per-run values are in
[`netspeed-1.json`](data/probe/20261219T054711Z/netspeed-1.json),
[`-2`](data/probe/20261219T054711Z/netspeed-2.json),
[`-3`](data/probe/20261219T054711Z/netspeed-3.json) and the `iperf3-*` files; aggregates
in [`summary.json`](data/probe/20261219T054711Z/summary.json) and
[`summary.md`](data/probe/20261219T054711Z/summary.md). The iperf3 column is the
receiver-side `sum_received` rate.

| Direction | Metric | Median | Min to max | Spread | iperf3 receiver-side median (min to max) | Ratio to iperf3 |
|---|---|---|---|---|---|---|
| Download | sustained | 417.7 | 391.1 to 455.2 | 15.3% | 451.4 (444.3 to 490.8) | 92.5% |
| Download | median | 359.9 | 321.7 to 413.6 | 25.5% | | 79.7% |
| Download | average | 330.5 | 289.8 to 346.5 | 17.1% | | 73.2% |
| Upload | sustained | 307.2 | 209.0 to 316.2 | 34.9% | 311.8 (297.2 to 360.7) | 98.5% |
| Upload | median | 274.8 | 161.3 to 298.9 | 50.1% | | 88.1% |
| Upload | average | 242.6 | 154.2 to 281.2 | 52.3% | | 77.8% |
| Latency, idle (ms) | client-reported `ping` | 6.6 | 6.3 to 7.0 | | n/a (not comparable) | n/a |

iperf3 spread: download 10.3%, upload 20.4%. Latency under load (client's
`latency_download` / `latency_upload`, ms): 30.6 / 29.7, 34.9 / 68.5, 49.3 / 49.0 for
runs 1 to 3. Packet loss 0.0% in all runs; jitter 2.2 to 3.7 ms. All 6 phases ended on
`duration` with `high` confidence. iperf3 reported 180 to 984 TCP retransmits per
30 s phase.

The "Ratio to iperf3" column divides each netspeed-cli metric by iperf3's single
receiver-side rate, which is a whole-phase mean. The like-for-like quantity is
therefore **average**, not sustained: 73.2% (download) and 77.8% (upload). Sustained
is a trimmed percentile of interval samples and is not the same quantity as iperf3's
mean, so its higher ratios (92.5%, 98.5%) must not be read as the headline.

### Remaining differences between the two tools

- The Probe speaks **HTTP only**; iperf3 sends raw TCP. The gap includes HTTP framing and
  the Probe's request model (32 MiB per-request cap), so it is not a pure client-versus-iperf3
  gap. An HTTP-to-HTTP run against `bench_server` on this link was attempted three times and
  did not produce a valid baseline (see below).
- Different server processes and implementations on the iMac (`netspeed-probe` vs `iperf3 -s`).
- netspeed-cli reports interval samples (540 download and 471 upload samples in
  run 1) and derives sustained, median and average from them; iperf3 reports one total.
- The three runs are 30 s phases spread over about 7 to 8 minutes of wall time on a shared
  Wi-Fi link, so any change in radio conditions lands in both tools' spread but not
  necessarily equally.

### Where the Probe underperforms

On this link, netspeed-cli reading the Probe is lower than iperf3 on every like quantity:

- **Download:** average is 73.2% of iperf3 (330.5 vs 451.4 Mbit/s) and median is 79.7%.
  Sustained is 92.5%, below the 95% tolerance used by `compare.py`. Average and median are below iperf3 in
  all three runs; sustained is below in runs 2 and 3 but not run 1 (455.2 vs 451.4 Mbit/s,
  [values](data/probe/20261219T054711Z/summary.json)).
- **Upload:** average is 77.8% of iperf3 (242.6 vs 311.8 Mbit/s) and median is 88.1%.
  Sustained is 98.5%, within tolerance, but the run-to-run spread is much wider than
  iperf3's (sustained 34.9% vs 20.4%; average 52.3%). Run 3 is the low outlier
  (sustained 209.0, average 154.2 Mbit/s) and is kept in the data.
- **Burstiness:** within a phase, individual download samples range from about 17 to
  800 Mbit/s (run 1, [`netspeed-1.json`](data/probe/20261219T054711Z/netspeed-1.json)), which
  is why average, median and sustained diverge. This run does not show whether the
  variation comes from the Wi-Fi link, from HTTP, or from the Probe or client.

What this run does **not** establish: the cause of the gap (HTTP framing, Probe
implementation, client sampling or Wi-Fi), whether it persists on a wired link, or any
result above about 500 Mbit/s, wired Ethernet, WAN paths or other hosts. The iMac's
Wi-Fi details were not recorded in the run's metadata, no valid HTTP-to-HTTP baseline was
obtained, and only three repetitions were done.

### HTTP-to-HTTP baseline: not obtained

To separate HTTP framing from anything specific to the Probe, the same `run.sh` settings
were run against `bench_server` (`NS_TARGET=bench`, `--protocol http`, 1 stream, 30 s
phases, same iMac and Studio, interleaved with iperf3). It was attempted three times on
the same evening. None produced three successful netspeed-cli runs, so **no baseline
table is published and the HTTP share of the gap above is not known.**

| Attempt | Raw data | netspeed-cli runs failed | Error |
|---|---|---|---|
| 1 | [`20261219T060102Z`](data/probe/20261219T060102Z/) | 1 of 3 | run 3 download: `error decoding response body` |
| 2 | [`20261219T060703Z`](data/probe/20261219T060703Z/) | 3 of 3 | run 1 download `error decoding response body`; runs 2 and 3 upload `error sending request` to `/upload.php` |
| 3 | [`20261219T061715Z`](data/probe/20261219T061715Z/) | 3 of 3 | upload `error sending request` to `/upload.php` in every run |

Per-run status and error text are in each directory's `netspeed-N.json` and `run.log`
(failed runs exit 69). All 18 iperf3 runs in these three attempts completed. `run.sh`
marks each attempt as not publishable. Attempt 1 contains two successful netspeed-cli
runs, but two runs are below the three-repetition floor and are not used here.

The cause is unknown. The `bench_server` log recorded only its start line, so it does
not show whether the server saw the failing requests. Separate short runs of the same
netspeed-cli command against the same server, made between attempts 2 and 3 and not
recorded, did complete, so the failure was intermittent and appeared only inside
`run.sh`. Whether it is a netspeed-cli, `bench_server` or Wi-Fi problem is not established
and is left for a separate issue,
[#274](https://github.com/mapleDevJS/netspeed-cli/issues/274). The Probe run above had no failed measurements.

Loopback check for [#274](https://github.com/mapleDevJS/netspeed-cli/issues/274): the
same `run.sh` sequence (iperf3 `-R`, then netspeed-cli over `--protocol http` with
`NS_TARGET=bench`, then iperf3 upload; `NS_SINGLE=1 IPERF_STREAMS=1 NS_UNLIMITED_BYTES=1`)
was run with `HOST=127.0.0.1` on one Apple M2 Max Mac, netspeed-cli 0.18.0 at
`e9ea1e5`, iperf3 3.22.2, at 5 s and at 30 s per phase. The failure was **not observed**
and the runs wrote no stderr output. **The raw data was not retained and is not
published, so no count or other number from that check is claimed here and it cannot be
verified from this repository.** Loopback has no Wi-Fi loss, latency or resets, so this
neither clears nor implicates netspeed-cli, `bench_server` or the Wi-Fi link. The cause
remains unresolved; a run on the authorized wired setup, with the client-side connection
error captured and the data committed, is still needed.

### Reproduce

```sh
# server host (private address only; no authentication, plain HTTP)
iperf3 -s -p 5201 &
./target/release/netspeed-probe --listen SERVER_IP:8787 --allow-non-loopback --max-total-bytes 64GiB

# client host
HOST=SERVER_IP NS_TARGET=probe NS_SINGLE=1 IPERF_STREAMS=1 NS_UNLIMITED_BYTES=1 \
PROBE_ARGS="--max-total-bytes 64GiB" LINK_DESC="<describe the link>" benchmarks/run.sh
python3 benchmarks/redact_run.py benchmarks/results/<UTC> benchmarks/data/probe/<UTC> \
    --redact <client hostname> --redact <server hostname>
```
