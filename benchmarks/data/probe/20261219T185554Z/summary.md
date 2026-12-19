# Benchmark summary: 20261219T185554Z

## Environment

- **bench_server_port**: 8080
- **client_cpu**: Apple M2 Max
- **client_os**: Darwin 27.2.0 arm64
- **git_tree_dirty**: False
- **iperf3_omit_seconds**: 0
- **iperf3_parallel_streams**: 1
- **iperf3_port**: 5201
- **iperf3_version**: iperf 3.22.2 (cJSON 1.7.15)
- **link_description**: Wi-Fi, Mac Studio to iMac, develop 90a8e9d
- **link_speed_mbps**: unknown
- **mtu**: 1500
- **netspeed_cli_commit**: 90a8e9d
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
- **started_utc**: 2026-12-19T18:55:54Z
- **target_host**: HOST-2
- **traffic_shaping**: none recorded

## Throughput (Mbit/s)

Median of runs; spread is (max - min) / median.

| Direction | Tool / metric | Runs | Median | Min | Max | Spread |
|---|---|---|---|---|---|---|
| download | iperf3 | 3 | 496.9 | 489.4 | 501.3 | 2.4% |
| download | netspeed-cli sustained | 3 | 573.3 | 513.6 | 594.2 | 14.1% |
| download | netspeed-cli median | 3 | 549.5 | 476.9 | 568.2 | 16.6% |
| download | netspeed-cli average | 3 | 469.6 | 398.0 | 479.9 | 17.5% |
| upload | iperf3 | 3 | 358.3 | 338.6 | 372.6 | 9.5% |
| upload | netspeed-cli sustained | 3 | 317.5 | 316.1 | 320.0 | 1.2% |
| upload | netspeed-cli median | 3 | 309.6 | 302.2 | 310.4 | 2.6% |
| upload | netspeed-cli average | 3 | 274.9 | 270.4 | 298.7 | 10.3% |

## netspeed-cli sustained vs iperf3

| Direction | Ratio | Transport | Ended because | Confidence |
|---|---|---|---|---|
| download | 115.4% | http | duration | 3 high / 0 low |
| upload | 88.6% | http | duration | 3 high / 0 low |

## Findings

- download: netspeed-cli sustained is 115.4% of iperf3. Higher than iperf3 is suspicious: the sustained value trims low samples, so it can read above the plain average. Compare the average and median before drawing conclusions.
- upload: netspeed-cli sustained is 88.6% of iperf3 (below 95%): netspeed-cli UNDERPERFORMS here.
