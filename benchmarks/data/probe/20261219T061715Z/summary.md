# Benchmark summary: 20261219T061715Z

## Environment

- **bench_server_port**: 8080
- **client_cpu**: Apple M2 Max
- **client_os**: Darwin 27.2.0 arm64
- **git_tree_dirty**: False
- **iperf3_omit_seconds**: 0
- **iperf3_parallel_streams**: 1
- **iperf3_port**: 5201
- **iperf3_version**: iperf 3.22.2 (cJSON 1.7.15)
- **link_description**: Wi-Fi, same network, different floors of a townhouse; client Mac Studio 802.11ax 6GHz ch37 160MHz; server iMac 802.11ac 5GHz ch157 80MHz -56dBm tx 975 (iMac figures read before the first baseline attempt); HTTP-to-HTTP baseline against bench_server, third attempt after two attempts with netspeed-cli failures
- **link_speed_mbps**: unknown
- **mtu**: 1500
- **netspeed_cli_commit**: cd32376
- **netspeed_cli_version**: netspeed-cli 0.18.0
- **netspeed_command**: netspeed-cli --server-url http://HOST-2:8080 --protocol http --duration 30s --single --unlimited-bytes true --format json --no-history
- **netspeed_protocol_requested**: http
- **netspeed_single_connection**: True
- **netspeed_target**: bench
- **netspeed_unlimited_bytes**: True
- **nic**: en1
- **phase_seconds**: 30
- **probe_args**: not recorded
- **probe_port**: 8787
- **runs**: 3
- **schema**: netspeed-benchmark-meta/1
- **servers_started_by_script**: False
- **started_utc**: 2026-12-19T06:17:15Z
- **target_host**: HOST-2
- **traffic_shaping**: none recorded

## Throughput (Mbit/s)

Median of runs; spread is (max - min) / median.

| Direction | Tool / metric | Runs | Median | Min | Max | Spread |
|---|---|---|---|---|---|---|
| download | iperf3 | 3 | 344.1 | 249.7 | 452.9 | 59.1% |
| download | netspeed-cli sustained | 0 | n/a | n/a | n/a | n/a |
| download | netspeed-cli median | 0 | n/a | n/a | n/a | n/a |
| download | netspeed-cli average | 0 | n/a | n/a | n/a | n/a |
| upload | iperf3 | 3 | 309.9 | 272.3 | 324.8 | 16.9% |
| upload | netspeed-cli sustained | 0 | n/a | n/a | n/a | n/a |
| upload | netspeed-cli median | 0 | n/a | n/a | n/a | n/a |
| upload | netspeed-cli average | 0 | n/a | n/a | n/a | n/a |

## netspeed-cli sustained vs iperf3

| Direction | Ratio | Transport | Ended because | Confidence |
|---|---|---|---|---|
| download | n/a | n/a | n/a | 0 high / 0 low |
| upload | n/a | n/a | n/a | 0 high / 0 low |

## Findings

- download: no comparable data (iperf3 or netspeed-cli runs missing).
- upload: no comparable data (iperf3 or netspeed-cli runs missing).
- 3 netspeed-cli run(s) failed or were unreadable.
