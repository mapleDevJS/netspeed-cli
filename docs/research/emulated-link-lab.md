# Emulated-link lab: data and limits

Throwaway lab for [Build a throwaway emulated-link lab](https://github.com/mapleDevJS/netspeed-cli/issues/387),
run on 2026-12-31 (UTC). It measures netspeed-cli 0.19.0 (methodology 2.0) on the links and against
the limits agreed in [How much error is acceptable, and on which emulated links?](https://github.com/mapleDevJS/netspeed-cli/issues/388).
It is not the permanent benchmark, and 0.19.0 is a baseline that was not expected to pass.

blip v0.12.0 was also run, in the same shuffled rounds. Its results are held back until the
maintainer approves publishing them. Nothing here says how the two tools compare.

## Short answer

- **The links are accurate enough to judge a tool up to 1 Gbit/s.** Before and after the run,
  iperf3 reached 98.6% to 100% of the theoretical maximum on Slow, Cable, Fibre, Gigabit, Bloated
  and Unsteady. Idle delay was within 0.1 ms wherever the delay is steady.
  Distant download is the exception; see [Limits](#limits).
- **Average speed is close to the receiver's count.** On the pass/fail links the median error of
  the plain average is -4.0% to +2.6% for downloads and -7.7% to +14.0% for uploads. All upload
  errors above 1% high are on raw TCP.
- **Sustained upload speed is not usable as it stands.** Its median error runs from -54% to +75%,
  and it is missing from 98 of 480 default runs. Upload bytes are credited in lumps, so many 50 ms
  samples are zero.
- **Idle latency reads high on the speedtest.net paths** by 1.5 to 13 ms, because the first probe
  includes connection setup. The Probe path is within 0.3 ms, except on Unsteady.
- **Latency under load on Slow downloads reads 64 to 77 ms** when the probes took about 41 ms on the
  wire. Most probes opened a new connection, and the setup time is counted.
- **20-second HTTP runs fail on Slow and Lossy** (10 of 10) at the default 10 s timeout. With
  `--timeout 60` they work (10 of 10).

## Setup

One Lima VM (`vz`, Ubuntu 24.04 arm64, kernel 6.8.0-155, 8 vCPU, 8 GiB, no host mounts) on an
Apple M2 Max. Each lane is four network namespaces with no route out:

```text
client -- router a == bottleneck == router b -- server
```

- `htb` and the queue sit at the bottleneck. `netem` adds half the round-trip delay in each
  direction on the far side of it. Loss is applied in each direction at the full rate.
- Slower links ran in three lanes at once, each on its own two CPUs. Fibre, Gigabit and
  Multi-gigabit ran alone on six CPUs.
- An idle CPU in this VM wakes about 4.6 ms late, which first showed up as false latency. A
  lowest-priority busy loop keeps the lane's CPUs awake; the late wake-ups drop to about 0.05 ms.

| Component | Version |
| --- | --- |
| netspeed-cli, `bench_server`, `netspeed-probe` 0.1.0 | commit `e75ffc6`, release build, rustc 1.101.0 |
| blip | 0.12.0, commit `307e83f`, release build |
| iperf3 / irtt / tcpdump | 3.16 / 0.9.0 / 4.99.4 |

```bash
# VM and tools
limactl create --name=netspeed-lab --vm-type=vz --cpus=8 --memory=8 --disk=30 --mount-none template:ubuntu-24.04
sudo apt-get install build-essential pkg-config iperf3 irtt tcpdump ethtool "linux-modules-extra-$(uname -r)"
cargo build --release --locked -p netspeed-cli --bin netspeed-cli --example bench_server
cargo build --release --locked -p netspeed-probe
# Runs, inside the VM as root
bash full-run.sh      # 740 runs
bash follow-up.sh     # 10 more: 20 s runs with --timeout 60
# Analysis
python3 -I analyze.py RESULTS_DIR --csv netspeed-runs.csv > netspeed-summary.txt
```

Every pass/fail link has 20 runs of each tool path, and every observation link has 5. Five
20-second HTTP runs were added per pass/fail link. Order was shuffled in each round. `lab.py` holds
the exact command for each tool.

## References

- **Bytes:** `tcpdump` at both ends, reduced to unique TCP payload bytes per 10 ms.
- **Latency:** `irtt` beside every run, one UDP packet every 20 ms (50 ms on Slow).
- **Probes on the wire:** send time and time to the first response byte of each request.

| Check | Result |
| --- | --- |
| Byte counter against transfers of known size, before the run | PASS, 28 of 28 exact |
| iperf3 and idle delay against the configured link, before the run | PASS, except Distant download |
| The same checks repeated after the run | PASS, 22 of 22 exact on all 11 links; same exception |
| Cable alone against Cable beside two other lanes | PASS, 95.56 and 95.60 Mbit/s |
| Packets addressed outside the lab | PASS, 0 in all 750 runs |
| Packets lost by the captures | PASS, 0 in all 750 runs |

The references were accepted before any tool's error was looked at. No limit was loosened.

## Netspeed 0.19.0 results

Full tables: [`netspeed-summary.txt`](emulated-link-lab/netspeed-summary.txt). Every run and metric:
[`netspeed-runs.csv`](emulated-link-lab/netspeed-runs.csv).

### Upload speed: average against sustained

Median error against the receiver's rate in the same window, 20 runs each.

| Link | HTTP average | HTTP sustained | Raw average | Raw sustained | Probe average | Probe sustained |
| --- | --- | --- | --- | --- | --- | --- |
| Slow | -4.9% | -53.6%, 9 missing | -7.7% | all missing | -4.7% | -48.1%, 13 missing |
| Cable | +0.4% | -14.0%, 12 missing | +6.1% | +2.1%, 2 missing | -0.3% | -18.9%, 5 missing |
| Fibre | -0.3% | +22.1% | -0.6% | +8.7% | -0.1% | +28.3% |
| Gigabit | -0.6% | +15.1% | -1.5% | +75.4% | -0.4% | +14.9% |
| Distant | -0.1% | +20.4% | +9.8% | all missing | +0.3% | +20.1% |
| Bloated | +0.3% | -1.9% | +14.0% | +61.8% | -2.2% | +15.0% |
| Lossy | -0.9% | -1.3% | -4.0% | -18.4% | -0.5% | -1.7% |
| Unsteady | +0.7% | -13.0%, 9 missing | -3.8% | +9.6% | +0.5% | -6.7%, 8 missing |

Medians hide the spread: on Cable over HTTP, single sustained results range from about -92% to +49%.
A 20-second run does not fix it (Unsteady -32.7%, Fibre +18.1%).

### Download speed

Sustained download is within 3% or so on Slow, Cable, Fibre, Bloated and Unsteady. It reads about
5% high on Gigabit, 4% to 9% high on Distant and 6% to 12% low on Lossy. On Gigabit the 256 MiB cap
ends the transfer after about 2.5 seconds, so ramp-up is a larger share of the window.

### Latency

| Link | Idle error, HTTP / raw / Probe | Reported under download load, HTTP / raw / Probe | `irtt` at the same time |
| --- | --- | --- | --- |
| Slow | +5.5 / +5.4 / +0.1 ms | 70 / 64 / 77 ms | 40 ms |
| Cable | +3.3 / +2.9 / +0.3 ms | 21 / 20 / 21 ms | 20 ms |
| Fibre | +1.6 / +1.6 / 0.0 ms | 11 / 11 / 11 ms | 10 ms |
| Gigabit | +1.6 / +1.5 / 0.0 ms | 11 / 10 / 11 ms | 10 ms |
| Distant | +12.8 / +12.9 / 0.0 ms | 104 / 100 / 104 ms | 100 ms |
| Bloated | +3.0 / +2.8 / 0.0 ms | 114 / 116 / 129 ms | 136 to 146 ms |
| Lossy | +10.8 / +5.8 / +0.3 ms | 54 / 49 / 43 ms | 40 ms |
| Unsteady | +6.8 / +6.4 / +9.6 ms | 26 / 25 / 27 ms | 23 ms |

- **Extra connections.** On Slow downloads, 23 to 34 of about 37 probes used a new connection. On
  Unsteady, 18 of 20 Probe runs opened extra connections during the idle test.
- **Likely cause, from reading the code and not proved by a separate test:** Netspeed drops each
  probe's response without reading the body, and both lab servers send header and body in separate
  packets. If the body has not arrived, the connection cannot be reused. A server that sends both
  in one packet may not show this.
- **Bloated:** Netspeed waits for each probe before sending the next, so it takes fewer samples while
  the queue is full. That may explain why it reads lower than `irtt`.

## Limits

- **Windows are estimated.** Netspeed does not report when its measured window starts, so the
  analysis uses one second after the first byte, for five seconds or until the bytes stop. Errors
  of a few percent on ramping links (Distant, Gigabit) may come partly from this.
- **No volume check.** Netspeed's JSON has no byte count, so the average speed is checked instead.
- **Distant download capacity.** Four iperf3 streams reached only 78% of the maximum in a short
  window (upload 93% to 97%), so the 10% capacity limit there may depend on test length.
- **Unsteady under load.** Keeping packets in order raises loaded delay by about 2 to 3 ms. `irtt`
  sees the same, so it stays a fair reference.
- **Speed ceiling.** Accuracy claims stop at 1 Gbit/s. Multi-gigabit (2.5 Gbit/s) is for observation
  only: it uses segmentation offload, and client, server and captures share one computer.
- **What a VM cannot show:** real network cards and drivers, Wi-Fi, competing traffic, internet
  routes, how real speedtest.net servers behave, or macOS and Windows.
- **Loss is random and independent.** Bursty loss was not tested.
- **Reuse.** Data used to choose the statistics cannot also prove 3.0. That needs new runs.

## Raw data

The raw records (captures reduced to 10 ms bins, every `irtt` sample, wire probe times and each
tool's own JSON) are kept by the maintainer and are not in this branch. The Netspeed part is 575
files, 4.9 MB compressed, and can be published on request.
