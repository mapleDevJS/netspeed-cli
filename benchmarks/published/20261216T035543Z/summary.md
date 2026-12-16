# Benchmark summary: 20261216T035543Z

## Environment

- **bench_server_port**: 8080
- **client_cpu**: Apple M2 Max
- **client_os**: Darwin 27.2.0 arm64
- **git_tree_dirty**: False
- **iperf3_omit_seconds**: 0
- **iperf3_parallel_streams**: 4
- **iperf3_port**: 5201
- **iperf3_version**: iperf 3.22.1 (cJSON 1.7.15)
- **link_description**: loopback (lo0), same host, macOS; not a WAN test; 4 streams each (netspeed-cli default, iperf3 -P 4); after raw-upload chunk change
- **link_speed_mbps**: unknown
- **mtu**: unknown
- **netspeed_cli_commit**: a4a2129
- **netspeed_cli_version**: netspeed-cli 0.14.1
- **netspeed_command**: netspeed-cli --server-url http://127.0.0.1:8080 --protocol raw --duration 30s --format json --no-history
- **netspeed_protocol_requested**: raw
- **netspeed_single_connection**: False
- **nic**: unknown
- **phase_seconds**: 30
- **runs**: 3
- **schema**: netspeed-benchmark-meta/1
- **servers_started_by_script**: True
- **started_utc**: 2026-12-16T03:55:43Z
- **target_host**: 127.0.0.1
- **traffic_shaping**: none recorded

## Throughput (Mbit/s)

Median of runs; spread is (max - min) / median.

| Direction | Tool / metric | Runs | Median | Min | Max | Spread |
|---|---|---|---|---|---|---|
| download | iperf3 | 3 | 35,618.2 | 35,549.2 | 35,831.1 | 0.8% |
| download | netspeed-cli sustained | 3 | 87,067.8 | 86,848.6 | 87,155.4 | 0.4% |
| download | netspeed-cli median | 3 | 82,817.9 | 82,598.6 | 83,190.7 | 0.7% |
| download | netspeed-cli average | 3 | 83,139.7 | 82,907.9 | 83,435.7 | 0.6% |
| upload | iperf3 | 3 | 35,709.8 | 35,581.1 | 35,746.8 | 0.5% |
| upload | netspeed-cli sustained | 3 | 65,335.0 | 65,321.6 | 65,452.8 | 0.2% |
| upload | netspeed-cli median | 3 | 64,061.2 | 64,014.9 | 64,078.5 | 0.1% |
| upload | netspeed-cli average | 3 | 64,066.8 | 64,052.7 | 64,115.7 | 0.1% |

## netspeed-cli sustained vs iperf3

| Direction | Ratio | Transport | Ended because | Confidence |
|---|---|---|---|---|
| download | 244.4% | raw_tcp | duration | 3 high / 0 low |
| upload | 183.0% | raw_tcp | duration | 3 high / 0 low |

## Findings

- download: netspeed-cli sustained is 244.4% of iperf3. Higher than iperf3 is suspicious: the sustained value trims low samples and takes a high percentile, so it can read above the plain average. Compare the average and median before drawing conclusions.
- upload: netspeed-cli sustained is 183.0% of iperf3. Higher than iperf3 is suspicious: the sustained value trims low samples and takes a high percentile, so it can read above the plain average. Compare the average and median before drawing conclusions.
