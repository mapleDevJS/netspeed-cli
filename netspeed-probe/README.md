# netspeed-probe

A small, bounded HTTP endpoint that `netspeed-cli --probe-url` can measure instead of
speedtest.net. It is a separate MIT-licensed package in the
[netspeed-cli repository](https://github.com/mapleDevJS/netspeed-cli), built and run on
its own.

> **Stage 1 scope.** The Probe has been exercised only with the client and Probe on one
> machine, over loopback, in CI. That says nothing about a link between two machines and
> nothing about your internet connection. Loopback speeds are not internet speeds and are
> not a benchmark. Two-machine use on a private network is a separate, later stage; a public
> or customer deployment is out of scope. The package is not published yet.

## What a result means

`netspeed-cli --probe-url` reports latency, download and upload for the **path to that
Probe**. It never contacts speedtest.net, does not look up your location or IP, and does not
fall back to speedtest.net when the Probe is unavailable.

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

`SIZE` is a byte count with an optional `KiB`, `MiB` or `GiB` suffix. A default client run
(256 MiB cap per phase) moves about 512 MiB, so the total cap allows a few runs per Probe
process.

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
