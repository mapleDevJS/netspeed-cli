# Probe first run: private network

Measure the path between two machines you control on a private network, using
`netspeed-probe` on the server and `netspeed-cli --probe-url` on the client. The result
describes that path only. It is not your internet connection, and it is not a capacity
benchmark. See [netspeed-probe/README.md](../netspeed-probe/README.md) for limits and the
full scope.

The Probe is not published yet. Build both binaries from source at the pilot candidate commit
`0345491` (from `develop`), and record the commit with your results. It includes the Probe-specific
error tips and error causes that the `v0.18.0` tag lacks. This guide is not inside older tags, so
read it online.

## You need

- Two machines on the same private network (for example home LAN), each with a Rust toolchain.
- For a first run, put both machines on wired Ethernet if you can. Wi-Fi can be unstable, and a noisy first result is hard to tell from a problem with the tool.
- The server's private address, for example `192.168.1.50`. Do not use a public address.
- A host firewall rule that allows only your client's address to reach TCP port `8787`.

## 1. Build (both machines)

```bash
git clone https://github.com/mapleDevJS/netspeed-cli.git
cd netspeed-cli
git checkout 0345491
cargo build --release --locked -p netspeed-probe -p netspeed-cli
```

## 2. Start the Probe (server)

```bash
./target/release/netspeed-probe --listen 192.168.1.50:8787 --allow-non-loopback
```

It prints its address and limits, then waits. Leave it running only while you measure.
It has no authentication and no encryption. Keep the default limits.

If it exits with `Address already in use`, stop here. An older Probe (or another program) holds
that port, and steps 3 and 4 would measure *that* process, possibly one whose byte budget is
already spent (`429`). Stop the old one, or pick another port with `--listen`.

## 3. Check it is reachable (client)

```bash
curl -s http://192.168.1.50:8787/netspeed-probe/v1/identity
```

Expected: a JSON object with `"service":"netspeed-probe"` and `"api_version":1`.
If this fails, fix the address, firewall or bind address before going on.

## 4. Measure (client)

```bash
./target/release/netspeed-cli --probe-url http://192.168.1.50:8787
```

For scripts, add `--format json`. Human output names the Probe as the target and says
"path to this Probe only".

Keep the default flags for a first run. `--duration` removes the default 256 MiB per-phase
cap, so on a fast link one run can move more than the Probe's whole 2 GiB budget
(`--max-total-bytes`) and fail with `429`. In a two-VM rehearsal, one `--duration 5s` phase
moved 1.46 GB. For longer runs, start the Probe with a larger `--max-total-bytes` first.

## What a good run looks like

| Field | Human output | JSON field |
|---|---|---|
| Latency, jitter, packet loss | `Latency … · Jitter … · Packet loss …` | `ping`, `jitter`, `packet_loss` |
| Download | `Download …` with a rating | `download`, `download_grade` |
| Upload | `Upload …` with a rating | `upload`, `upload_grade` |
| Probe identity | `Server: Netspeed Probe` | `server.sponsor` |
| Success | exit code `0` | exit code `0` |

Illustrative output, **not a measurement** (the layout is real, the numbers are made up; real
network Probe figures are tracked in #247; see the
[Probe benchmark](../benchmarks/README.md#probe-benchmark-ns_targetprobe) method):

```text
  ↓  Download …                                       940 Mb/s
  ↑  Upload …                                         930 Mb/s
  ◈  Latency 0.6 ms   ·   Jitter 0.1 ms   ·   Packet loss 0.0%
  Server: Netspeed Probe
  Target: 192.168.1.50:8787 · path to this Probe only
```

Bits per second are shown in human units (for example Mb/s or Gb/s). The JSON values are in
bits per second.

A one-minute walkthrough for a recording or live demo is in [Probe demo script](PROBE_DEMO.md).

## Stop the Probe

Press Ctrl-C in its terminal, or send SIGTERM. The Probe keeps no state.

## If something goes wrong

| Symptom | Exit code | Likely cause and fix |
|---|---|---|
| "could not be reached" or "timed out" | `69` | Probe not running, wrong address, or firewall blocks port 8787. Re-run step 3. |
| Wrong or incompatible endpoint | `69` | Something other than the Probe is on that port. Stop it or change `--listen`. |
| "Download/Upload byte cap limited the measurement" warning | `0` | A very fast link reached the per-phase cap. The result is valid but marked low confidence. |
| Run fails after a previous run, or an upload `429` on a run with `--duration` | `69` | The Probe's total byte budget (`--max-total-bytes`, default 2 GiB) is used up. Restart the Probe; for `--duration` runs, raise `--max-total-bytes`. |
| Ctrl-C during a run | `130` | Stopped by you. No partial result is reported. |
| "Download degraded: N of 4 streams failed" warning | `0` | One transfer stream dropped. The run still reports a result, but treat it as unreliable. Rerun; if it repeats, check the link (try wired) and the Probe's terminal. |
| "Download test failed" or "Upload test failed" | `69` | The transfer to the Probe broke mid-run. Confirm the Probe is still running (step 3), look at its terminal for errors or limits, rerun, and try a wired link. The error includes the underlying cause (for example a connection reset or timeout); include it in your report. |
| Probe stops answering mid-session | `69` | Check its terminal, restart it, and confirm with step 3. The client gives "timed out" until it is back. |

A redirect is reported as a failure and is never followed. Proxies from the environment are
not used.

## Tell us how it went (pilot)

If you are taking part in the private pilot, please reply in the
[tester thread](https://github.com/mapleDevJS/netspeed-cli/discussions/200) with short,
anonymized answers. Do not paste IP addresses or hostnames.

- Did you reach a successful measurement (exit `0`) without help? If not, which step stopped you?
- Roughly how long from opening this guide to your first result?
- What was confusing, missing or wrong in the guide or the output?
- Would you run it again for a real task (for example after changing a switch, cable or VLAN)? Have you?
- Commit under test and path type (wired or Wi-Fi). See the labels below.

## Share results safely

Share the command, the client and Probe build commit, the exit code and the rating or numbers.
Do not share raw IP addresses or hostnames. Describe the hosts as "server A" and "client B".

Example labels for an evidence note:

- Commit under test: `<sha>`
- Path: wired LAN, client and server on one switch (or Wi-Fi, if that is what you used)
- Result: exit `0`, download `<value>`, upload `<value>`, latency `<value>`
