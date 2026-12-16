# Benchmark summary: 20261216T013659Z

## Environment

- **bench_server_port**: 8080
- **client_cpu**: Apple M2 Max
- **client_os**: Darwin 27.2.0 arm64
- **git_tree_dirty**: False
- **iperf3_omit_seconds**: 0
- **iperf3_port**: 5201
- **iperf3_version**: iperf 3.22.1 (cJSON 1.7.15)
- **link_description**: loopback (lo0), same host, macOS; not a WAN test
- **link_speed_mbps**: unknown
- **mtu**: unknown
- **netspeed_cli_commit**: 5020e88
- **netspeed_cli_version**: netspeed-cli 0.14.1
- **netspeed_command**: netspeed-cli --server-url http://127.0.0.1:8080 --protocol raw --duration 30s --format json --no-history
- **netspeed_protocol_requested**: raw
- **nic**: unknown
- **phase_seconds**: 30
- **runs**: 3
- **schema**: netspeed-benchmark-meta/1
- **servers_started_by_script**: True
- **started_utc**: 2026-12-16T01:36:59Z
- **target_host**: 127.0.0.1
- **traffic_shaping**: none recorded

## Throughput (Mbit/s)

Median of runs; spread is (max - min) / median.

| Direction | Tool / metric | Runs | Median | Min | Max | Spread |
|---|---|---|---|---|---|---|
| download | iperf3 | 3 | 114,163.7 | 113,564.2 | 114,240.5 | 0.6% |
| download | netspeed-cli sustained | 3 | 86,361.3 | 86,123.4 | 86,548.2 | 0.5% |
| download | netspeed-cli median | 3 | 82,776.0 | 82,581.3 | 82,827.9 | 0.3% |
| download | netspeed-cli average | 3 | 82,808.0 | 82,589.9 | 83,008.4 | 0.5% |
| upload | iperf3 | 3 | 105,415.7 | 105,065.0 | 105,528.0 | 0.4% |
| upload | netspeed-cli sustained | 3 | 50,873.0 | 50,715.7 | 50,984.4 | 0.5% |
| upload | netspeed-cli median | 3 | 50,349.2 | 50,254.0 | 50,434.4 | 0.4% |
| upload | netspeed-cli average | 3 | 50,371.4 | 50,240.9 | 50,489.9 | 0.5% |

## netspeed-cli sustained vs iperf3

| Direction | Ratio | Transport | Ended because | Confidence |
|---|---|---|---|---|
| download | 75.6% | raw_tcp | duration | 3 high / 0 low |
| upload | 48.3% | raw_tcp | duration | 3 high / 0 low |

## Findings

- download: netspeed-cli sustained is 75.6% of iperf3 (below 95%): netspeed-cli UNDERPERFORMS here.
- upload: netspeed-cli sustained is 48.3% of iperf3 (below 95%): netspeed-cli UNDERPERFORMS here.
