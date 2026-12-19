<!--
Template for the Probe section of benchmarks/RESULTS.md (issue #247). Not published
results: every value below is a placeholder to be replaced from committed raw data in
benchmarks/data/probe/<UTC>/. Delete this comment and any row you cannot fill. Do not
round to flatter, drop an unfavorable row, or compare dissimilar metrics as equal.
-->

## Probe over a real link (`--probe-url`)

Run `<UTC>`, netspeed-cli `<version>` (`<commit>`, tree clean: `<yes/no>`), netspeed-probe
`<version>` (api `<api_version>`). Emitted `methodology_version`: **`<from meta.json>`**
([methodology](../docs/METHODOLOGY.md); the documented version is `<x.y.z>`). Raw data:
[`data/probe/<UTC>/`](data/probe/<UTC>/).

This is a quantitative benchmark of one link on one occasion. It is not a general
accuracy claim, not a speedtest.net comparison, and not evidence of equivalence with
`iperf3` or Ookla.

### Setup

| Item | Value |
|---|---|
| Link | `<wired Ethernet / VPS over private link; speed, cable, switches>` |
| Client / Probe host roles | `<client OS, CPU>` / `<server OS, CPU>` |
| NIC, MTU, shaping | `<...>` |
| Probe flags | `<PROBE_ARGS: listen scope, --max-total-bytes, --max-request-bytes>` |
| Client flags | `<netspeed_command from meta.json>` |
| Streams | netspeed-cli `<n>`, iperf3 `<n>` |
| Phase duration, byte caps | `<s>`; `<client cap / unlimited>`; `<Probe caps>` |
| Test order, repetitions | iperf3 download, Probe, iperf3 upload, interleaved; `<n>` runs |
| Background load | `<none / describe>` |
| Units | Mbit/s (decimal, 1,000,000 bit/s) |

### Results

Median of `<n>` runs; min to max; spread = (max - min) / median. Each value links to
its raw file.

| Direction | Metric | Median | Min to max | Spread | iperf3 receiver-side median | Ratio |
|---|---|---|---|---|---|---|
| Download | sustained | `<>` | `<>` | `<>` | `<>` | `<>` |
| Download | median | `<>` | `<>` | `<>` | | |
| Download | average | `<>` | `<>` | `<>` | | |
| Upload | sustained | `<>` | `<>` | `<>` | `<>` | `<>` |
| Upload | median | `<>` | `<>` | `<>` | | |
| Upload | average | `<>` | `<>` | `<>` | | |
| Latency (idle, ms) | mean of 8 HTTP probes | `<>` | `<>` | `<>` | n/a (not comparable) | n/a |

Termination reason and confidence per run: `<all duration/high, or list exceptions>`.

### Remaining differences between the two tools

`<HTTP vs raw TCP framing; Probe single-process server vs iperf3; sustained is a trimmed
percentile and can read above the average; Probe caps; anything else observed.>`

### Where the Probe underperforms

`<List every case where the Probe or the client reads lower than the baseline, with
numbers and links. If none was found, write exactly: "No disadvantage was supported by
this run. Measured: <what, on which link, n runs>. Not measured: <what remains
unknown, for example links above 1 Gbit/s, WAN paths, other hosts, HTTP-to-HTTP
comparison>.">`

### Reproduce

`<exact command lines from run.log / meta.json, with addresses shown as placeholders>`
