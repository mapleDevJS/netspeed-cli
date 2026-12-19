# netspeed-probe

A small, bounded HTTP endpoint that `netspeed-cli --probe-url` can measure instead of
speedtest.net. It is a separate MIT-licensed package in the
[netspeed-cli repository](https://github.com/mapleDevJS/netspeed-cli), built and run on
its own.

> **Scope.** Stage 1 exercised the Probe with the client and Probe on one machine, over
> loopback, in CI. Stage 2 adds one rehearsal between two machines on a private home LAN
> (see [Two-machine rehearsal](#two-machine-rehearsal-private-lan)). Neither says anything
> about your internet connection, and neither is a capacity benchmark. For what is supported
> beyond loopback, and what is not, see
> [Deployment topologies and limits](#deployment-topologies-and-limits). A public or customer
> deployment is out of scope. The package is not published yet.

## What a result means

`netspeed-cli --probe-url` reports latency, download and upload for the **path to that
Probe**. It never contacts speedtest.net, does not look up your location or IP, and does not
fall back to speedtest.net when the Probe is unavailable.

For a copy-paste first run between two machines on a private network, see
[Probe first run](../docs/PROBE_FIRST_RUN.md).

## Build, start, stop, verify

```bash
cargo build --release -p netspeed-probe -p netspeed-cli

# Start (foreground). Prints the address and limits, then waits.
./target/release/netspeed-probe --listen 127.0.0.1:8787

# Verify from another shell: the identity document, then a measurement.
curl -s http://127.0.0.1:8787/netspeed-probe/v1/identity
./target/release/netspeed-cli --probe-url http://127.0.0.1:8787 --format json

# Stop: Ctrl-C, or SIGTERM. The Probe keeps no state.
```

## Options and default limits

The Probe listens on loopback by default and refuses any other address unless you pass
`--allow-non-loopback`. It speaks plain HTTP with no authentication: use it only on loopback
or a trusted private network, never on the public internet.

| Option | Default | Scope and unit |
|---|---|---|
| `--listen ADDR:PORT` | `127.0.0.1:8787` | Bind address. Port `0` picks a free port; the chosen one is printed. |
| `--allow-non-loopback` | off | Permit a non-loopback `--listen` address. |
| `--max-connections N` | `8` | Simultaneous TCP connections. An extra connection receives `503` and is closed. The client uses up to 4 transfer streams plus a latency monitor. |
| `--max-request-bytes SIZE` | `32MiB` (33,554,432 bytes) | Payload bytes for one request: a download body or an upload `Content-Length`. A larger request receives `413`. |
| `--max-total-bytes SIZE` | `2GiB` (2,147,483,648 bytes) | Download plus upload payload bytes for the whole process lifetime. A request that would exceed it receives `429`. Restart the Probe to reset. Latency and identity requests are not counted. |
| `--request-timeout SECONDS` | `60` | Wall-clock limit for one request including its transfer. The connection is closed when it is exceeded. A client that is idle between requests for 10 seconds is also disconnected. |
| `--max-connections-per-client N` | off | Simultaneous connections per source IP. An extra connection from that address receives `429` and is closed. |
| `--max-bytes-per-client SIZE` | off | Share of `--max-total-bytes` one source IP may use. A request that would exceed it receives `429`. |
| `--max-requests-per-second N` | off | Requests per second per source IP, in fixed one-second windows. Latency and identity requests count. A request over the rate receives `429` and the connection is closed. |

The three per-client options are opt-in; with none set, behavior is unchanged. They key on
the TCP peer address (IPv6 grouped by /64, IPv4-mapped addresses as IPv4), so clients behind
one NAT or proxy share a budget. At most 4096
addresses are tracked at once; when all are active, a new address is refused with `429`.
A refused request does not spend the global byte budget. The advertised `limits` in the
identity document include the three values (`null` when off).

`SIZE` is a byte count with an optional `KiB`, `MiB` or `GiB` suffix. A default client run
(256 MiB cap per phase) moves about 512 MiB, so the total cap allows a few runs per Probe
process.

## Two-machine rehearsal (private LAN)

To measure the path between two machines you control on a trusted private network, run the
Probe on one and the client on the other. Bind the Probe to that machine's private address,
never a public one, and keep any host firewall from blocking the port.

```bash
# Probe host
./target/release/netspeed-probe --listen 10.0.0.246:8787 --allow-non-loopback

# Client host: measures, then prompts you to stop and restart the Probe
bash scripts/probe-lan-rehearsal.sh http://10.0.0.246:8787 probe-lan-evidence

# Same, plus a macOS packet capture limited to netspeed-cli's own packets
PROBE_CAPTURE_IFACE=en1 sudo -E bash scripts/probe-lan-rehearsal.sh http://10.0.0.246:8787
```

The script records the hosts, interface and build hash, one measurement, a stopped Probe
(exit `69`), a restarted Probe, a non-Probe HTTP server (exit `69`), the byte limits the Probe
advertises, and, with the capture, that `netspeed-cli` exchanged packets only with the client
and Probe addresses. Without the capture that row is `NOT RUN`. The raw capture contains every packet on that interface, so it lives in a private temporary directory and is deleted when the script exits; the evidence folder keeps only per-address packet counts. The capture attributes packets
to a process, so it does not cover name resolution done by another process; the rehearsal uses
an IP address, so none is expected. A result describes that LAN path over its Wi-Fi or
Ethernet link at that moment. It is not an office-to-internet measurement.

## Deployment topologies and limits

Loopback-only stays the default. Binding anything else needs `--allow-non-loopback`, and the
Probe then still has no authentication and no encryption. Treat that flag as a statement that
the network path is yours to trust.

### Supported: trusted private network

The only topology that has been exercised outside loopback is the one in
[Two-machine rehearsal](#two-machine-rehearsal-private-lan): one Probe and one client on a
private LAN you control.

- Bind to that machine's private address, never `0.0.0.0` or a public address.
- Restrict who can reach the port with the host firewall or network rules (allow-list the
  client addresses). The Probe does no allow-listing itself.
- Keep the Probe's default limits, or lower them. Raise them only for a reason you can state.
- Run it only while you measure, and stop it afterwards. Fail closed: if the firewall or bind
  address is wrong, the safe outcome is that the client cannot connect (exit `69`), not that the
  port is reachable more widely.

### Reverse proxy: not verified

No reverse-proxy topology has been tested, so none is supported. In particular:

- **TLS is unsupported end to end.** `--probe-url` accepts only a plain `http://` URL, so a
  client cannot speak TLS to a Probe or to a TLS-terminating proxy. Do not put an `https://`
  front in front of it and expect the client to work.
- A proxy would also have to forward `Content-Length` uploads unbuffered and not follow or
  rewrite redirects (the client never follows them) for results to mean anything. None of this
  has been checked.
- If you experiment anyway, keep the Probe on loopback or a private address that only the proxy
  can reach, and put authentication, allow-listing and rate limits in the proxy. Those controls
  then belong to the proxy; the Probe does not provide them.

### What the limits do and do not protect against

| Concern | Covered? |
|---|---|
| Runaway memory or disk from one huge request | Partly: `--max-request-bytes` and `--request-timeout` bound a single request. |
| Total data served over the process lifetime | Yes: `--max-total-bytes`. |
| Too many simultaneous connections | Yes, opt-in per source IP with `--max-connections-per-client`; `--max-connections` caps them globally. |
| Unauthenticated or unwanted clients | **No.** Anyone who can reach the port can use it. |
| Abuse by an allowed client | Partly, opt-in: `--max-connections-per-client`, `--max-bytes-per-client` and `--max-requests-per-second` are meant to stop one source IP starving the others. They are covered by loopback tests only; the LAN rehearsal does not exercise them. Without them, one client can hold every connection slot or spend the whole `--max-total-bytes`. Limits are per IP, so many addresses (or one NAT) are not distinguished. |
| Resource exhaustion by slow or numerous clients | Limited: the idle (10 s) and request timeouts free slots, but a client can reconnect and refill them. |
| Interception or tampering on the path | **No.** Traffic is plain HTTP. Measurement payloads are random bytes, but anyone on the path can observe or alter them and the identity document. |
| Public internet exposure | **Unsupported.** Never expose a Probe publicly. |

Authentication and TLS are not covered at all: that is a gap in the Probe, not a
setting you have missed. Any such feature needs a separate, bounded proposal for maintainer
review.

## What the client does when something goes wrong

| Situation | Client behavior |
|---|---|
| Probe not running, unreachable, or silent for 5 s | Exit `69`, "could not be reached" or "timed out". No measurement, no fallback. |
| Wrong or incompatible endpoint (HTTP error, not a Probe, other API version) | Exit `69` before any measurement, naming the problem. |
| A redirect | Reported as a failure; never followed. Proxies from the environment are not used. |
| A Probe limit is exceeded mid-run (`413`, `429`, `503`, or a closed connection) | The run fails with exit `69`; no successful measurement is reported. |
| Ctrl-C during a measurement | Exit `130`, nothing on stdout. Partial results are not supported. |

With `--format json` or `jsonl`, failures are a machine-readable error envelope on stdout
with the same exit code.

## HTTP API (version 1)

| Request | Response |
|---|---|
| `GET /netspeed-probe/v1/identity` | JSON: `service` (`netspeed-probe`), `api_version` (`1`), `version`, and the active `limits`. The client refuses anything else. |
| `GET /latency.txt` | `test=test\n`. Latency is the elapsed time of this small request and its response: an application-level HTTP round trip, not ICMP ping and not one-way latency. |
| `GET /random<N>x<N>.jpg` | `N*N*2` pseudo-random bytes (the speedtest file names the client already uses). |
| `POST /upload.php` | Reads `Content-Length` bytes and answers `size=<bytes>`. Chunked uploads receive `411`. |

## Test it

```bash
cargo test -p netspeed-probe -- --include-ignored   # socket tests bind loopback only
```

The `probe-loopback` job of `ci.yml` runs the exact client and Probe builds together on a
standard GitHub-hosted Ubuntu runner in a network namespace that has only a loopback
interface, and traces every connection attempt of the client. To reproduce it on a disposable
Linux machine you control (root, `strace`, `python3`, `curl`, `iproute2` required):

```bash
cargo build --locked --release -p netspeed-cli -p netspeed-probe
sudo bash scripts/probe-loopback-rehearsal.sh probe-evidence
```

## License

MIT. See [LICENSE](LICENSE).
