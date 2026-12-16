# Benchmark summary: 20261216T034937Z

## Environment

- **bench_server_port**: 8080
- **client_cpu**: Apple M2 Max
- **client_os**: Darwin 27.2.0 arm64
- **git_tree_dirty**: False
- **iperf3_omit_seconds**: 0
- **iperf3_parallel_streams**: 1
- **iperf3_port**: 5201
- **iperf3_version**: iperf 3.22.1 (cJSON 1.7.15)
- **link_description**: loopback (lo0), same host, macOS; not a WAN test; single stream each (netspeed-cli --single, iperf3 -P 1); after raw-upload chunk change
- **link_speed_mbps**: unknown
- **mtu**: unknown
- **netspeed_cli_commit**: a4a2129
- **netspeed_cli_version**: netspeed-cli 0.14.1
- **netspeed_command**: netspeed-cli --server-url http://127.0.0.1:8080 --protocol raw --duration 30s --single --format json --no-history
- **netspeed_protocol_requested**: raw
- **netspeed_single_connection**: True
- **nic**: unknown
- **phase_seconds**: 30
- **runs**: 3
- **schema**: netspeed-benchmark-meta/1
- **servers_started_by_script**: True
- **started_utc**: 2026-12-16T03:49:37Z
- **target_host**: 127.0.0.1
- **traffic_shaping**: none recorded

## Throughput (Mbit/s)

Median of runs; spread is (max - min) / median.

| Direction | Tool / metric | Runs | Median | Min | Max | Spread |
|---|---|---|---|---|---|---|
| download | iperf3 | 3 | 120,462.8 | 119,999.6 | 120,527.0 | 0.4% |
| download | netspeed-cli sustained | 3 | 99,363.0 | 99,299.8 | 99,393.5 | 0.1% |
| download | netspeed-cli median | 3 | 98,894.3 | 98,781.1 | 98,939.6 | 0.2% |
| download | netspeed-cli average | 3 | 98,509.2 | 98,476.6 | 98,651.7 | 0.2% |
| upload | iperf3 | 3 | 110,120.8 | 108,171.9 | 110,933.7 | 2.5% |
| upload | netspeed-cli sustained | 3 | 83,210.4 | 82,683.8 | 83,534.9 | 1.0% |
| upload | netspeed-cli median | 3 | 82,684.8 | 81,984.3 | 82,686.4 | 0.8% |
| upload | netspeed-cli average | 3 | 82,491.3 | 81,533.5 | 82,535.6 | 1.2% |

## netspeed-cli sustained vs iperf3

| Direction | Ratio | Transport | Ended because | Confidence |
|---|---|---|---|---|
| download | 82.5% | raw_tcp | duration | 3 high / 0 low |
| upload | 75.6% | raw_tcp | duration | 3 high / 0 low |

## Findings

- download: netspeed-cli sustained is 82.5% of iperf3 (below 95%): netspeed-cli UNDERPERFORMS here.
- upload: netspeed-cli sustained is 75.6% of iperf3 (below 95%): netspeed-cli UNDERPERFORMS here.
