# Benchmark summary: 20261216T202154Z

## Environment

- **bench_server_port**: 8080
- **client_cpu**: Apple M2 Max
- **client_os**: Darwin 27.2.0 arm64
- **git_tree_dirty**: False
- **iperf3_omit_seconds**: 0
- **iperf3_parallel_streams**: 1
- **iperf3_port**: 5201
- **iperf3_version**: iperf 3.22.1 (cJSON 1.7.15)
- **link_description**: loopback, same host
- **link_speed_mbps**: unknown
- **mtu**: 16384
- **netspeed_cli_commit**: 804f304
- **netspeed_cli_version**: netspeed-cli 0.14.1
- **netspeed_command**: netspeed-cli --server-url http://127.0.0.1:8080 --protocol raw --duration 30s --single --format json --no-history
- **netspeed_protocol_requested**: raw
- **netspeed_single_connection**: True
- **nic**: lo0
- **phase_seconds**: 30
- **runs**: 3
- **schema**: netspeed-benchmark-meta/1
- **servers_started_by_script**: True
- **started_utc**: 2026-12-16T20:21:54Z
- **target_host**: 127.0.0.1
- **traffic_shaping**: none recorded

## Throughput (Mbit/s)

Median of runs; spread is (max - min) / median.

| Direction | Tool / metric | Runs | Median | Min | Max | Spread |
|---|---|---|---|---|---|---|
| download | iperf3 | 3 | 98,783.1 | 95,735.4 | 105,517.0 | 9.9% |
| download | netspeed-cli sustained | 3 | 127,525.4 | 127,253.6 | 127,729.7 | 0.4% |
| download | netspeed-cli median | 3 | 125,057.2 | 124,740.2 | 126,177.4 | 1.1% |
| download | netspeed-cli average | 3 | 118,695.7 | 118,425.7 | 125,755.9 | 6.2% |
| upload | iperf3 | 3 | 101,408.6 | 92,855.2 | 102,441.9 | 9.5% |
| upload | netspeed-cli sustained | 3 | 82,278.1 | 82,212.8 | 82,356.7 | 0.2% |
| upload | netspeed-cli median | 3 | 81,334.0 | 81,016.4 | 81,347.1 | 0.4% |
| upload | netspeed-cli average | 3 | 80,861.7 | 78,020.8 | 81,206.6 | 3.9% |

## netspeed-cli sustained vs iperf3

| Direction | Ratio | Transport | Ended because | Confidence |
|---|---|---|---|---|
| download | 129.1% | raw_tcp | duration | 3 high / 0 low |
| upload | 81.1% | raw_tcp | duration | 3 high / 0 low |

## Findings

- download: netspeed-cli sustained is 129.1% of iperf3. Higher than iperf3 is suspicious: the sustained value trims low samples and takes a high percentile, so it can read above the plain average. Compare the average and median before drawing conclusions.
- upload: netspeed-cli sustained is 81.1% of iperf3 (below 95%): netspeed-cli UNDERPERFORMS here.
