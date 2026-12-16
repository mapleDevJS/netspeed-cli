# Benchmark summary: 20261216T023707Z

## Environment

- **bench_server_port**: 8080
- **client_cpu**: Apple M2 Max
- **client_os**: Darwin 27.2.0 arm64
- **git_tree_dirty**: False
- **iperf3_omit_seconds**: 0
- **iperf3_parallel_streams**: 1
- **iperf3_port**: 5201
- **iperf3_version**: iperf 3.22.1 (cJSON 1.7.15)
- **link_description**: loopback (lo0), same host, macOS; not a WAN test; single stream each (netspeed-cli --single, iperf3 -P 1)
- **link_speed_mbps**: unknown
- **mtu**: unknown
- **netspeed_cli_commit**: 23c190d
- **netspeed_cli_version**: netspeed-cli 0.14.1
- **netspeed_command**: netspeed-cli --server-url http://127.0.0.1:8080 --protocol raw --duration 30s --single --format json --no-history
- **netspeed_protocol_requested**: raw
- **netspeed_single_connection**: True
- **nic**: unknown
- **phase_seconds**: 30
- **runs**: 3
- **schema**: netspeed-benchmark-meta/1
- **servers_started_by_script**: True
- **started_utc**: 2026-12-16T02:37:07Z
- **target_host**: 127.0.0.1
- **traffic_shaping**: none recorded

## Throughput (Mbit/s)

Median of runs; spread is (max - min) / median.

| Direction | Tool / metric | Runs | Median | Min | Max | Spread |
|---|---|---|---|---|---|---|
| download | iperf3 | 3 | 121,097.3 | 120,576.2 | 121,314.2 | 0.6% |
| download | netspeed-cli sustained | 3 | 99,068.4 | 98,902.9 | 99,090.0 | 0.2% |
| download | netspeed-cli median | 3 | 98,585.3 | 98,469.3 | 98,661.8 | 0.2% |
| download | netspeed-cli average | 3 | 98,312.8 | 98,310.3 | 98,428.6 | 0.1% |
| upload | iperf3 | 3 | 110,208.5 | 109,662.8 | 111,208.4 | 1.4% |
| upload | netspeed-cli sustained | 3 | 47,798.3 | 46,881.3 | 48,040.7 | 2.4% |
| upload | netspeed-cli median | 3 | 47,558.1 | 46,586.0 | 47,800.0 | 2.6% |
| upload | netspeed-cli average | 3 | 47,644.2 | 46,616.6 | 47,757.9 | 2.4% |

## netspeed-cli sustained vs iperf3

| Direction | Ratio | Transport | Ended because | Confidence |
|---|---|---|---|---|
| download | 81.8% | raw_tcp | duration | 3 high / 0 low |
| upload | 43.4% | raw_tcp | duration | 3 high / 0 low |

## Findings

- download: netspeed-cli sustained is 81.8% of iperf3 (below 95%): netspeed-cli UNDERPERFORMS here.
- upload: netspeed-cli sustained is 43.4% of iperf3 (below 95%): netspeed-cli UNDERPERFORMS here.
