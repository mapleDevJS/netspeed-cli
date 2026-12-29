# Benchmark summary: 20261219T060102Z

## Environment

- **bench_server_port**: 8080
- **client_cpu**: Apple M2 Max
- **client_os**: Darwin 27.2.0 arm64
- **git_tree_dirty**: False
- **iperf3_omit_seconds**: 0
- **iperf3_parallel_streams**: 1
- **iperf3_port**: 5201
- **iperf3_version**: iperf 3.22.2 (cJSON 1.7.15)
- **link_description**: Wi-Fi, same network, different floors of a townhouse; client Mac Studio 802.11ax 6GHz ch37 160MHz -51dBm tx 1361; server iMac 802.11ac 5GHz ch157 80MHz -56dBm tx 975 (iMac figures read before the run); HTTP-to-HTTP baseline against bench_server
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
- **started_utc**: 2026-12-19T06:01:02Z
- **target_host**: HOST-2
- **traffic_shaping**: none recorded

## Throughput (Mbit/s)

Median of runs; spread is (max - min) / median.

| Direction | Tool / metric | Runs | Median | Min | Max | Spread |
|---|---|---|---|---|---|---|
| download | iperf3 | 3 | 464.2 | 436.2 | 517.6 | 17.5% |
| download | netspeed-cli sustained | 2 | 478.4 | 469.6 | 487.2 | 3.7% |
| download | netspeed-cli median | 2 | 417.6 | 389.0 | 446.2 | 13.7% |
| download | netspeed-cli average | 2 | 352.8 | 346.6 | 358.9 | 3.5% |
| upload | iperf3 | 3 | 352.5 | 330.5 | 362.4 | 9.1% |
| upload | netspeed-cli sustained | 2 | 355.1 | 285.8 | 424.3 | 39.0% |
| upload | netspeed-cli median | 2 | 310.8 | 254.6 | 367.0 | 36.2% |
| upload | netspeed-cli average | 2 | 280.8 | 227.2 | 334.4 | 38.2% |

## netspeed-cli sustained vs iperf3

| Direction | Ratio | Transport | Ended because | Confidence |
|---|---|---|---|---|
| download | 103.1% | http | duration | 2 high / 0 low |
| upload | 100.7% | http | duration | 2 high / 0 low |

## Findings

- download: netspeed-cli sustained is 103.1% of iperf3 (within tolerance).
- upload: netspeed-cli sustained is 100.7% of iperf3 (within tolerance).
- 1 netspeed-cli run(s) failed or were unreadable.
