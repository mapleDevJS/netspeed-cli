# Benchmark summary: 20261216T014449Z

## Environment

- **bench_server_port**: 8080
- **client_cpu**: Apple M2 Max
- **client_os**: Darwin 27.2.0 arm64
- **git_tree_dirty**: False
- **iperf3_omit_seconds**: 0
- **iperf3_port**: 5201
- **iperf3_version**: iperf 3.22.1 (cJSON 1.7.15)
- **link_description**: loopback (lo0), same host, macOS; not a WAN test; HTTP transport, 1 repetition
- **link_speed_mbps**: unknown
- **mtu**: unknown
- **netspeed_cli_commit**: 5020e88
- **netspeed_cli_version**: netspeed-cli 0.14.1
- **netspeed_command**: netspeed-cli --server-url http://127.0.0.1:8080 --protocol http --duration 30s --format json --no-history
- **netspeed_protocol_requested**: http
- **nic**: unknown
- **phase_seconds**: 30
- **runs**: 1
- **schema**: netspeed-benchmark-meta/1
- **servers_started_by_script**: True
- **started_utc**: 2026-12-16T01:44:49Z
- **target_host**: 127.0.0.1
- **traffic_shaping**: none recorded

## Throughput (Mbit/s)

Median of runs; spread is (max - min) / median.

| Direction | Tool / metric | Runs | Median | Min | Max | Spread |
|---|---|---|---|---|---|---|
| download | iperf3 | 1 | 114,365.1 | 114,365.1 | 114,365.1 | 0.0% |
| download | netspeed-cli sustained | 1 | 77,308.2 | 77,308.2 | 77,308.2 | 0.0% |
| download | netspeed-cli median | 1 | 73,306.8 | 73,306.8 | 73,306.8 | 0.0% |
| download | netspeed-cli average | 1 | 73,265.6 | 73,265.6 | 73,265.6 | 0.0% |
| upload | iperf3 | 1 | 105,458.4 | 105,458.4 | 105,458.4 | 0.0% |
| upload | netspeed-cli sustained | 1 | 78,824.1 | 78,824.1 | 78,824.1 | 0.0% |
| upload | netspeed-cli median | 1 | 76,118.8 | 76,118.8 | 76,118.8 | 0.0% |
| upload | netspeed-cli average | 1 | 76,256.9 | 76,256.9 | 76,256.9 | 0.0% |

## netspeed-cli sustained vs iperf3

| Direction | Ratio | Transport | Ended because | Confidence |
|---|---|---|---|---|
| download | 67.6% | http | duration | 1 high / 0 low |
| upload | 74.7% | http | duration | 1 high / 0 low |

## Findings

- download: netspeed-cli sustained is 67.6% of iperf3 (below 95%): netspeed-cli UNDERPERFORMS here.
- upload: netspeed-cli sustained is 74.7% of iperf3 (below 95%): netspeed-cli UNDERPERFORMS here.
