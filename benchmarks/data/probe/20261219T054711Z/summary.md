# Benchmark summary: 20261219T054711Z

## Environment

- **bench_server_port**: 8080
- **client_cpu**: Apple M2 Max
- **client_os**: Darwin 27.2.0 arm64
- **git_tree_dirty**: False
- **iperf3_omit_seconds**: 0
- **iperf3_parallel_streams**: 1
- **iperf3_port**: 5201
- **iperf3_version**: iperf 3.22.2 (cJSON 1.7.15)
- **link_description**: Wi-Fi, same AP/network, different floors of a townhouse; client Mac Studio 6GHz ch37 160MHz 802.11ax -50dBm; server iMac Wi-Fi band not recorded at run time
- **link_speed_mbps**: unknown
- **methodology_versions_emitted**: ['2.0.0']
- **mtu**: 1500
- **netspeed_cli_commit**: 91d4686
- **netspeed_cli_version**: netspeed-cli 0.18.0
- **netspeed_command**: netspeed-cli --probe-url http://HOST-2:8787 --duration 30s --single --unlimited-bytes true --format json --no-history
- **netspeed_protocol_requested**: http
- **netspeed_single_connection**: True
- **netspeed_target**: probe
- **netspeed_unlimited_bytes**: True
- **nic**: en1
- **phase_seconds**: 30
- **probe_args**: --max-total-bytes 64GiB
- **probe_port**: 8787
- **probe_versions_seen**: [{'api_version': 1, 'version': '0.1.0'}]
- **runs**: 3
- **schema**: netspeed-benchmark-meta/1
- **servers_started_by_script**: False
- **started_utc**: 2026-12-19T05:47:11Z
- **target_host**: HOST-2
- **traffic_shaping**: none recorded

## Throughput (Mbit/s)

Median of runs; spread is (max - min) / median.

| Direction | Tool / metric | Runs | Median | Min | Max | Spread |
|---|---|---|---|---|---|---|
| download | iperf3 | 3 | 451.4 | 444.3 | 490.8 | 10.3% |
| download | netspeed-cli sustained | 3 | 417.7 | 391.1 | 455.2 | 15.3% |
| download | netspeed-cli median | 3 | 359.9 | 321.7 | 413.6 | 25.5% |
| download | netspeed-cli average | 3 | 330.5 | 289.8 | 346.5 | 17.1% |
| upload | iperf3 | 3 | 311.8 | 297.2 | 360.7 | 20.4% |
| upload | netspeed-cli sustained | 3 | 307.2 | 209.0 | 316.2 | 34.9% |
| upload | netspeed-cli median | 3 | 274.8 | 161.3 | 298.9 | 50.1% |
| upload | netspeed-cli average | 3 | 242.6 | 154.2 | 281.2 | 52.3% |

## netspeed-cli sustained vs iperf3

| Direction | Ratio | Transport | Ended because | Confidence |
|---|---|---|---|---|
| download | 92.5% | http | duration | 3 high / 0 low |
| upload | 98.5% | http | duration | 3 high / 0 low |

## Findings

- download: netspeed-cli sustained is 92.5% of iperf3 (below 95%): netspeed-cli UNDERPERFORMS here.
- upload: netspeed-cli sustained is 98.5% of iperf3 (within tolerance).
