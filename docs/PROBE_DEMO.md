# Probe demo script: private first run in about a minute

A short, repeatable demo of `netspeed-probe` and `netspeed-cli --probe-url` between two
machines you control. Use it as a screen recording or a live walkthrough. The full steps and
troubleshooting are in [Probe first run](PROBE_FIRST_RUN.md).

> **All output below is illustrative, not a measurement.** The layout matches the tool; the
> numbers and addresses are made up. Do not quote them. This demo makes no performance claim.
> For measured figures from one home Wi-Fi link, with their limits, see the
> [Probe results](../benchmarks/RESULTS.md#probe-over-a-real-link---probe-url).

## Before you record

- Build both binaries on both machines from the commit named in the first-run guide, and say
  that commit on screen.
- Use documentation addresses (`192.0.2.x`) or crop the terminal. Never show a real IP or
  hostname.
- Two terminals side by side: **server A** on the left, **client B** on the right.
- Prefer wired Ethernet so the demo is not about Wi-Fi noise.

## Script

| # | Where | Say | Run |
|---|---|---|---|
| 1 | A | "The Probe is a small bounded server. It binds to loopback unless I opt in, and it has no authentication, so it stays on a private network." | `./target/release/netspeed-probe --listen 192.0.2.50:8787 --allow-non-loopback` |
| 2 | B | "First check that it is reachable and is really a Probe." | `curl -s http://192.0.2.50:8787/netspeed-probe/v1/identity` |
| 3 | B | "Now measure the path to that Probe. It never contacts speedtest.net." | `./target/release/netspeed-cli --probe-url http://192.0.2.50:8787` |
| 4 | A | "Stop the Probe." | Ctrl-C |
| 5 | B | "No fallback: if the Probe is gone, the run fails instead of measuring something else." | `./target/release/netspeed-cli --probe-url http://192.0.2.50:8787; echo "exit $?"` |

## What to expect on screen

Step 2 returns a JSON object with `"service":"netspeed-probe"` and `"api_version":1`.

Step 3, illustrative layout only:

```text
  ↓  Download …                                       940 Mb/s
  ↑  Upload …                                         930 Mb/s
  ◈  Latency 0.6 ms   ·   Jitter 0.1 ms   ·   Packet loss 0.0%
  Server: Netspeed Probe
  Target: 192.0.2.50:8787 · path to this Probe only
```

Step 5 shows a "could not be reached" error and `exit 69`.

## What to say at the end

- The result is the path between those two machines, not an internet speed test.
- It is for private networks you control. Do not expose a Probe to the internet.
- To try it yourself, follow [Probe first run](PROBE_FIRST_RUN.md) and tell us how it went.
