# Benchmark results

**Status: no published run yet.**

No comparison of netspeed-cli against `iperf3` has been published in this repository.
Until a run is added below, **no claim in this project's documentation has been
validated against `iperf3`**, and nothing here supports saying netspeed-cli is
accurate, equivalent to, or comparable with any other tool. The harness
([`README.md`](README.md)) exists and is tested; the data does not exist yet.

This file is a template and a contract. When a run is published it must follow the
rules below, including the unfavorable parts.

## How to read a published result

- Every table is a **median of at least 3 runs**, with min, max and spread.
- iperf3 is the baseline: its receiver-side goodput. netspeed-cli's **sustained**,
  **median** and **average** are all shown. Sustained is a trimmed percentile and can
  read above the average; see
  [`docs/METHODOLOGY.md`](../docs/METHODOLOGY.md#sustained-throughput).
- A ratio near 100% means netspeed-cli agrees with iperf3 **on that link, in that
  configuration, at that time**. It is not a general accuracy claim.
- Results from `bench_server` validate netspeed-cli's client and transport. They say
  nothing about speedtest.net servers.
- Ookla results, if any, are non-commercial research only and are never included here.

## Published runs

_None._

<!--
Template for each run. Copy the whole section, fill every field from the run's own
meta.json and summary.json, and keep the raw files in benchmarks/published/<id>/.
Do not hand-edit numbers; rerun instead.

### <UTC timestamp>: <one-line link description>

- **Raw data:** [`published/<id>/`](published/<id>/) (raw iperf3 and netspeed-cli JSON, `meta.json`, `summary.json`)
- **Commit:** `<netspeed_cli_commit>` (clean tree: yes/no), netspeed-cli `<version>`, methodology `<version>`, iperf3 `<version>`
- **Link:** <loopback | LAN | WAN>, <speed> Mbit/s, NIC `<nic>`, MTU `<mtu>`, shaping: `<traffic_shaping>`
- **Hardware:** client `<client_cpu>`, server `<...>`; other traffic: <none | describe>
- **Protocol / duration / runs:** `<raw|http>`, `<N>` s per phase, `<N>` runs

| Direction | iperf3 median | netspeed-cli sustained | median | average | sustained vs iperf3 | spread (iperf3 / netspeed) |
|---|---|---|---|---|---|---|
| download | … Mbit/s | … | … | … | …% | …% / …% |
| upload | … Mbit/s | … | … | … | …% | …% / …% |

**Interpretation.** <Two or three sentences. State what the numbers show and what they
do not.>

**Where netspeed-cli underperforms or is uncertain.** <Required. List every finding
from summary.md that is unfavorable: ratios under 95%, low-confidence runs, runs that
ended on max_bytes, high spread, anything the bench server may have limited. If there
is none, say "none observed" and why that may be a property of this link.>
-->

## Standing caveats

These apply to every run and are repeated from the [README](README.md#where-netspeed-cli-is-expected-to-underperform-iperf3):

- The default `--protocol http` and the default 256 MiB cap are **not** what the
  headline suite measures (it uses `--protocol raw --duration`). Quantify HTTP
  separately with `NS_PROTOCOL=http`.
- `bench_server` can limit throughput at very high speeds; that would lower
  netspeed-cli's number, not iperf3's.
- One link, one time. Repeat on other links and at other times before generalizing.
