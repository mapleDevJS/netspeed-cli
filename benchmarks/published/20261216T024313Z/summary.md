# Benchmark summary: 20261216T024313Z

## Environment

- **bench_server_port**: 8080
- **client_cpu**: Apple M2 Max
- **client_os**: Darwin 27.2.0 arm64
- **git_tree_dirty**: False
- **iperf3_omit_seconds**: 0
- **iperf3_parallel_streams**: 4
- **iperf3_port**: 5201
- **iperf3_version**: iperf 3.22.1 (cJSON 1.7.15)
- **link_description**: loopback (lo0), same host, macOS; not a WAN test; 4 streams each (netspeed-cli default, iperf3 -P 4)
- **link_speed_mbps**: unknown
- **mtu**: unknown
- **netspeed_cli_commit**: 23c190d
- **netspeed_cli_version**: netspeed-cli 0.14.1
- **netspeed_command**: netspeed-cli --server-url http://127.0.0.1:8080 --protocol raw --duration 30s --format json --no-history
- **netspeed_protocol_requested**: raw
- **netspeed_single_connection**: False
- **nic**: unknown
- **phase_seconds**: 30
- **runs**: 3
- **schema**: netspeed-benchmark-meta/1
- **servers_started_by_script**: True
- **started_utc**: 2026-12-16T02:43:13Z
- **target_host**: 127.0.0.1
- **traffic_shaping**: none recorded

## Throughput (Mbit/s)

Median of runs; spread is (max - min) / median.

| Direction | Tool / metric | Runs | Median | Min | Max | Spread |
|---|---|---|---|---|---|---|
| download | iperf3 | 3 | 35,864.8 | 35,728.4 | 35,908.9 | 0.5% |
| download | netspeed-cli sustained | 3 | 86,550.0 | 86,533.1 | 87,188.6 | 0.8% |
| download | netspeed-cli median | 3 | 82,265.1 | 82,117.4 | 82,687.7 | 0.7% |
| download | netspeed-cli average | 3 | 82,561.0 | 82,533.2 | 82,925.2 | 0.5% |
| upload | iperf3 | 3 | 35,568.5 | 35,541.2 | 35,743.4 | 0.6% |
| upload | netspeed-cli sustained | 3 | 52,250.5 | 51,736.0 | 52,382.3 | 1.2% |
| upload | netspeed-cli median | 3 | 51,727.5 | 51,054.9 | 51,861.6 | 1.6% |
| upload | netspeed-cli average | 3 | 51,785.0 | 51,112.4 | 51,907.4 | 1.5% |

## netspeed-cli sustained vs iperf3

| Direction | Ratio | Transport | Ended because | Confidence |
|---|---|---|---|---|
| download | 241.3% | raw_tcp | duration | 3 high / 0 low |
| upload | 146.9% | raw_tcp | duration | 3 high / 0 low |

## Findings

- download: netspeed-cli sustained is 241.3% of iperf3. Higher than iperf3 is suspicious: the sustained value trims low samples and takes a high percentile, so it can read above the plain average. Compare the average and median before drawing conclusions.
- upload: netspeed-cli sustained is 146.9% of iperf3. Higher than iperf3 is suspicious: the sustained value trims low samples and takes a high percentile, so it can read above the plain average. Compare the average and median before drawing conclusions.
