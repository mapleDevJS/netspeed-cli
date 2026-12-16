# Benchmark summary: 20261216T201505Z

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
- **netspeed_cli_commit**: fe0e742
- **netspeed_cli_version**: netspeed-cli 0.14.1
- **netspeed_command**: netspeed-cli --server-url http://127.0.0.1:8080 --protocol raw --duration 30s --single --format json --no-history
- **netspeed_protocol_requested**: raw
- **netspeed_single_connection**: True
- **nic**: lo0
- **phase_seconds**: 30
- **runs**: 3
- **schema**: netspeed-benchmark-meta/1
- **servers_started_by_script**: True
- **started_utc**: 2026-12-16T20:15:05Z
- **target_host**: 127.0.0.1
- **traffic_shaping**: none recorded

## Throughput (Mbit/s)

Median of runs; spread is (max - min) / median.

| Direction | Tool / metric | Runs | Median | Min | Max | Spread |
|---|---|---|---|---|---|---|
| download | iperf3 | 3 | 83,339.0 | 77,483.1 | 93,026.7 | 18.7% |
| download | netspeed-cli sustained | 3 | 116,564.3 | 103,990.3 | 127,533.7 | 20.2% |
| download | netspeed-cli median | 3 | 81,143.6 | 66,599.8 | 124,854.8 | 71.8% |
| download | netspeed-cli average | 3 | 84,030.7 | 71,806.1 | 118,249.2 | 55.3% |
| upload | iperf3 | 3 | 93,260.3 | 51,205.6 | 96,272.2 | 48.3% |
| upload | netspeed-cli sustained | 3 | 81,628.1 | 80,713.7 | 85,694.8 | 6.1% |
| upload | netspeed-cli median | 3 | 75,389.0 | 49,765.3 | 80,270.4 | 40.5% |
| upload | netspeed-cli average | 3 | 67,272.3 | 53,875.0 | 77,876.5 | 35.7% |

## netspeed-cli sustained vs iperf3

| Direction | Ratio | Transport | Ended because | Confidence |
|---|---|---|---|---|
| download | 139.9% | raw_tcp | duration | 3 high / 0 low |
| upload | 87.5% | raw_tcp | duration | 3 high / 0 low |

## Findings

- download: netspeed-cli sustained is 139.9% of iperf3. Higher than iperf3 is suspicious: the sustained value trims low samples and takes a high percentile, so it can read above the plain average. Compare the average and median before drawing conclusions.
- upload: netspeed-cli sustained is 87.5% of iperf3 (below 95%): netspeed-cli UNDERPERFORMS here.
