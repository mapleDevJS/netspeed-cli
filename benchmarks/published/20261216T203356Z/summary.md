# Benchmark summary: 20261216T203356Z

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
- **netspeed_cli_commit**: 804f304
- **netspeed_cli_version**: netspeed-cli 0.14.1
- **netspeed_command**: netspeed-cli --server-url http://127.0.0.1:8080 --protocol raw --duration 30s --format json --no-history
- **netspeed_protocol_requested**: raw
- **netspeed_single_connection**: False
- **nic**: lo0
- **phase_seconds**: 30
- **runs**: 3
- **schema**: netspeed-benchmark-meta/1
- **servers_started_by_script**: True
- **started_utc**: 2026-12-16T20:33:57Z
- **target_host**: 127.0.0.1
- **traffic_shaping**: none recorded

## Throughput (Mbit/s)

Median of runs; spread is (max - min) / median.

| Direction | Tool / metric | Runs | Median | Min | Max | Spread |
|---|---|---|---|---|---|---|
| download | iperf3 | 3 | 34,757.1 | 34,455.5 | 35,029.9 | 1.7% |
| download | netspeed-cli sustained | 3 | 97,763.7 | 96,541.7 | 97,840.3 | 1.3% |
| download | netspeed-cli median | 3 | 94,459.3 | 92,702.4 | 94,460.4 | 1.9% |
| download | netspeed-cli average | 3 | 94,263.1 | 92,668.9 | 94,351.5 | 1.8% |
| upload | iperf3 | 3 | 34,793.6 | 34,789.2 | 35,099.7 | 0.9% |
| upload | netspeed-cli sustained | 3 | 66,048.0 | 65,890.0 | 66,248.1 | 0.5% |
| upload | netspeed-cli median | 3 | 64,150.2 | 63,962.5 | 64,185.6 | 0.3% |
| upload | netspeed-cli average | 3 | 64,396.3 | 64,315.2 | 64,569.4 | 0.4% |

## netspeed-cli sustained vs iperf3

| Direction | Ratio | Transport | Ended because | Confidence |
|---|---|---|---|---|
| download | 281.3% | raw_tcp | duration | 3 high / 0 low |
| upload | 189.8% | raw_tcp | duration | 3 high / 0 low |

## Findings

- download: netspeed-cli sustained is 281.3% of iperf3. Higher than iperf3 is suspicious: the sustained value trims low samples and takes a high percentile, so it can read above the plain average. Compare the average and median before drawing conclusions.
- upload: netspeed-cli sustained is 189.8% of iperf3. Higher than iperf3 is suspicious: the sustained value trims low samples and takes a high percentile, so it can read above the plain average. Compare the average and median before drawing conclusions.
