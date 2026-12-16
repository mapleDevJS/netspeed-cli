# Benchmark summary: 20261216T202755Z

## Environment

- **bench_server_port**: 8080
- **client_cpu**: Apple M2 Max
- **client_os**: Darwin 27.2.0 arm64
- **git_tree_dirty**: False
- **iperf3_omit_seconds**: 0
- **iperf3_parallel_streams**: 4
- **iperf3_port**: 5201
- **iperf3_version**: iperf 3.22.1 (cJSON 1.7.15)
- **link_description**: loopback, same host
- **link_speed_mbps**: unknown
- **mtu**: 16384
- **netspeed_cli_commit**: fe0e742
- **netspeed_cli_version**: netspeed-cli 0.14.1
- **netspeed_command**: netspeed-cli --server-url http://127.0.0.1:8080 --protocol raw --duration 30s --format json --no-history
- **netspeed_protocol_requested**: raw
- **netspeed_single_connection**: False
- **nic**: lo0
- **phase_seconds**: 30
- **runs**: 3
- **schema**: netspeed-benchmark-meta/1
- **servers_started_by_script**: True
- **started_utc**: 2026-12-16T20:27:55Z
- **target_host**: 127.0.0.1
- **traffic_shaping**: none recorded

## Throughput (Mbit/s)

Median of runs; spread is (max - min) / median.

| Direction | Tool / metric | Runs | Median | Min | Max | Spread |
|---|---|---|---|---|---|---|
| download | iperf3 | 3 | 36,407.4 | 35,235.3 | 73,666.8 | 105.6% |
| download | netspeed-cli sustained | 3 | 97,835.6 | 97,021.3 | 105,479.0 | 8.6% |
| download | netspeed-cli median | 3 | 94,412.3 | 93,919.4 | 96,738.2 | 3.0% |
| download | netspeed-cli average | 3 | 94,246.1 | 93,727.6 | 96,545.3 | 3.0% |
| upload | iperf3 | 3 | 36,809.8 | 35,047.3 | 116,471.5 | 221.2% |
| upload | netspeed-cli sustained | 3 | 71,725.8 | 65,469.3 | 73,714.6 | 11.5% |
| upload | netspeed-cli median | 3 | 65,289.9 | 64,083.2 | 68,663.9 | 7.0% |
| upload | netspeed-cli average | 3 | 64,165.1 | 62,015.7 | 68,689.1 | 10.4% |

## netspeed-cli sustained vs iperf3

| Direction | Ratio | Transport | Ended because | Confidence |
|---|---|---|---|---|
| download | 268.7% | raw_tcp | duration | 3 high / 0 low |
| upload | 194.9% | raw_tcp | duration | 3 high / 0 low |

## Findings

- download: netspeed-cli sustained is 268.7% of iperf3. Higher than iperf3 is suspicious: the sustained value trims low samples and takes a high percentile, so it can read above the plain average. Compare the average and median before drawing conclusions.
- upload: netspeed-cli sustained is 194.9% of iperf3. Higher than iperf3 is suspicious: the sustained value trims low samples and takes a high percentile, so it can read above the plain average. Compare the average and median before drawing conclusions.
