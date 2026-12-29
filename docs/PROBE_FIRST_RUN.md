# Probe first run: private network

Measure the path between two machines you control on a private network, using
`netspeed-probe` on the server and `netspeed-cli --probe-url` on the client. The result
describes that path only. It is not your internet connection, and it is not a capacity
benchmark. See [netspeed-probe/README.md](../netspeed-probe/README.md) for limits and the
full scope.

The Probe has no published package or binary yet, so the server builds it from the `v0.18.0`
source tag with one command. The client uses the released `v0.18.0` CLI and needs no Rust. This
guide is newer than that tag, so read it online.

## You need

- Two machines you control on the same private network, for example your home LAN. A VPN such as
  Tailscale or WireGuard is fine too if you control every device on it, but only a LAN has been
  rehearsed so far. The result then describes the tunnel, so label it "VPN".
- Server: Linux or macOS, with [Rust](https://www.rust-lang.org/tools/install) 1.86 or newer and a
  C linker (`build-essential` on Debian or Ubuntu, the Xcode Command Line Tools on macOS).
- Client: any platform the [released CLI](../README.md#installation) supports.
- For a first run, put both machines on wired Ethernet if you can. Wi-Fi can be unstable, and a noisy first result is hard to tell from a problem with the tool.
- The server's private address, for example `192.168.1.50`. Do not use a public address.
- A host firewall rule that allows only your client's address to reach TCP port `8787`.

## 1. Install

On the server, build and install only the Probe:

```bash
cargo install --locked --git https://github.com/mapleDevJS/netspeed-cli --tag v0.18.0 netspeed-probe
netspeed-probe --version
```

Expected: `netspeed-probe 0.1.0`. The Probe has its own version number. If the command is not
found, add Cargo's bin directory (usually `~/.cargo/bin`) to your `PATH`.

On the client, install the CLI with Homebrew, Cargo or a release binary, as described in
[Installation](../README.md#installation), then check the version:

```bash
netspeed-cli --version
```

Expected: `netspeed-cli 0.18.0`. If yours differs, include it in your report.

## 2. Start the Probe (server)

> **Private networks only.** The Probe has no authentication and no encryption, and
> `--allow-non-loopback` does not check that the address is private. Anyone who can reach the port
> can use it. Do not listen on a public address or `0.0.0.0`, and do not forward the port.

```bash
netspeed-probe --listen 192.168.1.50:8787 --allow-non-loopback
```

It prints its address and limits, then waits. Leave it running only while you measure.
Keep the default limits.

If it exits with `Address already in use`, stop here. An older Probe (or another program) holds
that port, and steps 3 and 4 would measure *that* process, possibly one whose byte budget is
already spent (`429`). Stop the old one, or pick another port with `--listen`.

## 3. Check it is reachable (client)

```bash
curl -s http://192.168.1.50:8787/netspeed-probe/v1/identity
```

In Windows PowerShell, type `curl.exe` instead of `curl`.

Expected: a JSON object with `"service":"netspeed-probe"` and `"api_version":1`.
If this fails, fix the address, firewall or bind address before going on.

## 4. Measure (client)

```bash
netspeed-cli --probe-url http://192.168.1.50:8787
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

Illustrative output, **not a measurement** (the layout is real, the numbers are made up; for
measured figures from one home Wi-Fi link, see the
[Probe results](../benchmarks/RESULTS.md#probe-over-a-real-link---probe-url)):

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

Press Ctrl-C in its terminal, or send SIGTERM. The Probe keeps no state. To remove it, run
`cargo uninstall netspeed-probe`.

## If something goes wrong

Go by the `Error:` line and this table. In `v0.18.0`, the `Tip:` under an error (`suggestion` in
JSON) is written for speedtest.net runs. Ignore advice there about `--server`, `--single` or
proxies: it does not help with a Probe.

| Symptom | Exit code | Likely cause and fix |
|---|---|---|
| "could not be reached" or "timed out" | `69` | Probe not running, wrong address, or firewall blocks port 8787. Re-run step 3. |
| Wrong or incompatible endpoint | `69` | Something other than the Probe is on that port. Stop it or change `--listen`. |
| "Download/Upload byte cap limited the measurement" warning | `0` | A very fast link reached the per-phase cap. The result is valid but marked low confidence. |
| `429 Too Many Requests`, usually after earlier runs or with `--duration` | `69` | The Probe's total byte budget (`--max-total-bytes`, default 2 GiB) is used up. Restart the Probe; for `--duration` runs, raise `--max-total-bytes`. |
| Ctrl-C during a run | `130` | Stopped by you. No partial result is reported. |
| "Download degraded: N of 4 streams failed" warning | `0` | One transfer stream dropped. The run still reports a result, but treat it as unreliable. Rerun; if it repeats, check the link (try wired) and the Probe's terminal. |
| "Download test failed" or "Upload test failed" | `69` | The transfer to the Probe broke mid-run. Confirm the Probe is still running (step 3), look at its terminal for errors or limits, rerun, and try a wired link. Include the whole `Error:` line in your report, without the address. |
| Probe stops answering mid-session | `69` | Check its terminal, restart it, and confirm with step 3. The client gives "timed out" until it is back. |

A redirect is reported as a failure and is never followed. Proxies from the environment are
not used.

## Tell us how it went (pilot)

If you are taking part in the private pilot, please reply in the discussion linked in your
invitation with short, anonymized answers. Do not paste IP addresses or hostnames.

- Did you reach a successful measurement (exit `0`) without help? If not, which step stopped you?
- Did the server already have Rust? If not, roughly how long did installing it take?
- Not counting the Rust install, roughly how long from opening this guide to your first result?
- What was confusing, missing or wrong in the guide or the output?
- Would you run it again for a real task (for example after changing a switch, cable or VLAN)? Have you?
- Client and Probe versions, and path type (wired, Wi-Fi or VPN). See the labels below.

## Share results safely

Share the command, the client and Probe versions, the exit code and the rating or numbers.
Do not share raw IP addresses or hostnames. Describe the hosts as "server A" and "client B".

Example labels for an evidence note:

- Versions: `netspeed-cli 0.18.0`, `netspeed-probe 0.1.0` from tag `v0.18.0`
- Path: wired LAN, client and server on one switch (or Wi-Fi or VPN, if that is what you used)
- Result: exit `0`, download `<value>`, upload `<value>`, latency `<value>`
