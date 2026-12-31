# What servers confirm about uploaded bytes

Research note, 2026-12-30, against commit `e75ffc6`. It lists options and trade-offs and
does not choose one. No traffic was sent to any public test server.

Three different events are kept apart throughout:

- **TCP-acknowledged:** the peer's TCP stack took responsibility for the bytes. TCP itself
  says this does not mean that the application has them
  ([RFC 793, section 2.6](https://www.rfc-editor.org/rfc/rfc793.txt)).
- **Received by the server application:** the server process read the bytes.
- **Confirmed in a response:** the server application said so, and the client read it.

Today Netspeed counts a fourth, earlier event: **handed over**, to the HTTP library or to the
socket.

Evidence labels: **[doc]** vendor or standards text, **[source]** read in source code,
**[3rd-party]** reverse engineering or an independent client or emulation, **[measured]** a
throwaway loopback test on macOS (arm64), **[calc]** arithmetic, **[inferred]** our reasoning.

## Short answer

- **No path confirms part of a request.** All three send one response after a whole request
  or command. Nothing in between is confirmed by the application.
- **The Probe is the only path where the meaning is certain.** It answers after it has read
  exactly `Content-Length` bytes. For speedtest.net, both the HTTP and the raw TCP meaning
  come from third-party work; Ookla publishes no wire specification that we found.
- **Confirmation is coarse with today's sizes.** With four streams, each stream confirms every
  320, 256 and 64 ms over HTTP at 10, 100 and 1,000 Mbit/s, and every 13.4 s, 1.34 s and
  134 ms over raw TCP. At 10 Mbit/s a raw stream confirms only its first 512 KiB in a 5 s phase.
- **The comment in `src/upload.rs` is right about spikes but only partly describes today's
  code.** hyper takes up to 256 KiB of a request into its own queue before the first socket
  write. A request of 256 KiB or less is therefore already credited whole, at its *start*.
- **The operating system can give finer data, but only about TCP.** Linux and macOS expose
  enough to compute TCP-acknowledged bytes at any poll interval. Windows exposes counters from
  which it can only be estimated without administrator rights.
- **Raw TCP can reach those counters today; reqwest cannot.** tokio's `TcpStream` exposes the
  socket. reqwest 0.12.28 (and 0.13.6) hides it, so HTTP would need hyper used directly. Every
  option needs a small `unsafe` block or a crate that contains one.

## What each server path confirms

| | speedtest.net HTTP `POST upload.php` | speedtest.net raw TCP `UPLOAD <n> 0` | Netspeed Probe `POST /upload.php` |
|---|---|---|---|
| Response | A 2xx status. Body format not documented | `OK <n> <timestamp>`; early servers sent `OK <n> 0` [3rd-party] | `200`, body `size=<Content-Length>` [source] |
| What is confirmed | That the request was accepted; that every byte was read is [inferred] | `<n>` bytes, counting the command line, payload and final newline [3rd-party] | The Probe application read exactly that many body bytes [source] |
| When | After the request, as far as clients can tell. An early reply cannot be excluded | After the last byte of the command [3rd-party] | After the last body byte is read [source] |
| Granularity | One request: 1,024 to 2,000,000 bytes | One command: 512 KiB first, then 4 MiB | One request: up to 2,000,000 bytes from this client, 32 MiB by the Probe's default limit |
| Partial request at the cutoff | No response, nothing confirmed | No `OK`, nothing confirmed | No response; the connection closes |
| Server-side time | None known | Timestamp, apparently in ms; when it is taken is unknown | None |
| Can we change it? | No | No | Yes, it is in this repository |

Netspeed uses only part of this. HTTP checks the status and discards the body; raw TCP checks
only that the line starts with `OK` and ignores the number and the timestamp
([`upload.rs`](../../src/upload.rs), [`transport.rs`](../../src/transport.rs)).

### Evidence

**speedtest.net in general.** Ookla's support article says that the main test uses TCP with HTTP
as a fallback, and that "as the chunks are received by the server, the client will send more
chunks". For HTTP it says that chunks are "pushed to the server-side script via POST". It does
not say how bytes are counted or what a response means
([Ookla support](https://speedtest.zendesk.com/hc/en-us/articles/203845400-How-does-the-test-itself-work-How-is-the-result-calculated)) [doc].

**HTTP, all [3rd-party]:**

- `speedtest-go` adds a request to its total only after a 2xx response, and calls that
  "application-level upload confirmation"
  ([request.go](https://github.com/showwin/speedtest-go/blob/0c73bbd689fec957ec15d1516e007ad586a1e68c/speedtest/request.go)).
- `speedtest-cli` (Python) reads 11 bytes of the response and ignores them. It counts bytes as
  the HTTP library reads them, so it counts handed-over bytes, like Netspeed
  ([speedtest.py](https://github.com/sivel/speedtest-cli/blob/22210ca35228f0bbcef75a7c14587c4ecb875ab4/speedtest.py)).
- One nginx emulation of the old Speedtest Mini script returns `size=<number>`, computed from the
  form fields plus a constant, so not an exact byte count
  ([gist](https://gist.github.com/brycied00d/0be28e7cd48fd1611e75)). It says nothing about live
  servers.

**Raw TCP, all [3rd-party]:**

- The protocol was
  [reverse engineered in 2014](https://www.gkbrk.com/2014/12/reverse-engineering-the-speedtest-net-protocol),
  with the reply `OK 20 0`. A
  [later write-up](https://gist.github.com/sdstrowes/411fca9d900a846a704f68547941eb97) has a 2023
  comment showing `OK 20 1697019361382` from a server that reports version 2.9.2.
- `speedtest-go` parses the number as the acknowledged count, accepts any value from 0 to `<n>`,
  and subtracts the command overhead
  ([tcp.go](https://github.com/showwin/speedtest-go/blob/0c73bbd689fec957ec15d1516e007ad586a1e68c/speedtest/transport/tcp.go)).
  We found no report of a value below `<n>`.
- [`SpeedTest` (C++)](https://github.com/taganaka/SpeedTest/blob/b743996d617e63c065b8552165954dfd2b1f2918/SpeedTestClient.cpp)
  requires the reply to start with `OK <n> `.

**Probe [source].** `handle_request` copies the body to a sink, compares the count with
`Content-Length`, returns an error if they differ, and only then writes `size=<length>`
([`lib.rs`](../../netspeed-probe/src/lib.rs)).

## What Netspeed counts today

| | HTTP | Raw TCP |
|---|---|---|
| Counted when | hyper pulls a 16 KiB chunk from the body stream | `write_all` of a 64 KiB slice returns |
| Can be ahead of the network by | hyper's queue (16 chunks, 256 KiB) plus the kernel send buffer | The kernel send buffer |
| Most that can be counted but unconfirmed | One request per stream | One command per stream |

The queue limit is `MAX_BUF_LIST_BUFFERS = 16` in
[hyper 1.9.0](https://docs.rs/crate/hyper/1.9.0/source/src/proto/h1/io.rs) [source]. An in-memory
test recorded how much had been counted at hyper's first attempt to write to the socket
[measured]:

| Request size | Counted before the first socket write |
|---|---|
| 100,000 | 100,000 |
| 200,000 (today's initial size) | 200,000 |
| 800,000 | 262,144 |
| 2,000,000 | 262,144 |

The kernel buffer adds more. Linux autotunes up to a default maximum between 64 KiB and 4 MiB
([ip-sysctl](https://github.com/torvalds/linux/blob/v6.12/Documentation/networking/ip-sysctl.rst)) [doc].
The macOS test host started at 128 KiB with a 4 MiB autotuning limit [measured].

One loopback run shows how far apart the events can be. A server application read 2,000,000 bytes
at 10 Mbit/s [measured]:

| Time | Raw: handed over | Raw: TCP-acknowledged | Raw: read by the application | reqwest: counted | reqwest: read by the application |
|---|---|---|---|---|---|
| 250 ms | 1,441,792 | 1,155,540 | 313,615 | 2,000,000 | 308,127 |
| 500 ms | 2,000,000 | 1,792,540 | 627,356 | 2,000,000 | 621,884 |
| 750 ms | 2,000,000 | 2,000,000 | 940,690 | 2,000,000 | 936,104 |

This is a worst case for TCP acknowledgement: the *reader* was slow, so data waited in the server's
receive buffer. When the network is the bottleneck, that buffer should stay nearly empty and the
two values should be close [inferred].

## Client-side options per operating system

All of these report **TCP-acknowledged** bytes at best. None proves that the server application
read anything, and behind a proxy that terminates TCP they describe only the hop to that proxy.

| System | Interface | What it gives | Rights | Limits |
|---|---|---|---|---|
| Linux | `getsockopt(TCP_INFO)`, `tcpi_bytes_acked` | Cumulative acknowledged bytes, 64-bit. **Direct.** | None | Kernel 4.1 or later. Use the change from a baseline. Same struct has `tcpi_notsent_bytes` (4.6) |
| Linux | `ioctl(SIOCOUTQ)`, same as `TIOCOUTQ` | Bytes written but not acknowledged. Acknowledged = written − value | None | The manual page says "unsent"; the kernel computes unsent **plus** unacknowledged |
| macOS | `getsockopt(SO_NWRITE)` | Bytes in the send buffer. Acknowledged = written − value | None | The manual page says "not yet sent"; the kernel returns the whole buffer, which shrinks on acknowledgement |
| macOS | `getsockopt(TCP_CONNECTION_INFO)`, `tcpi_snd_sbbytes` | The same value, plus RTT and window | None | No cumulative acknowledged counter. `tcpi_txbytes` counts sent bytes |
| Windows | `WSAIoctl(SIO_TCP_INFO)`, `TCP_INFO_v0` | `BytesOut`, `BytesInFlight`, `BytesRetrans`. **Estimate only:** about `BytesOut` − `BytesInFlight`, perhaps also − `BytesRetrans` | None | Windows 10 1703 or later. Microsoft does not say whether `BytesOut` includes retransmissions. No field for data that Winsock still buffers |
| Windows | `GetPerTcpConnectionEStats`, `ThruBytesAcked` | Cumulative acknowledged bytes. **Direct.** | **Administrator**, to enable collection | Not practical for a normal CLI run |

Sources: Linux
[tcp.h](https://github.com/torvalds/linux/blob/v6.12/include/uapi/linux/tcp.h),
[tcp.c](https://github.com/torvalds/linux/blob/v6.12/net/ipv4/tcp.c),
[tcp_input.c](https://github.com/torvalds/linux/blob/v6.12/net/ipv4/tcp_input.c),
[tcp(7)](https://man7.org/linux/man-pages/man7/tcp.7.html); macOS
[tcp.h](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/bsd/netinet/tcp.h),
[tcp_usrreq.c](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/bsd/netinet/tcp_usrreq.c),
[tcp_input.c](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/bsd/netinet/tcp_input.c),
[uipc_socket.c](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/bsd/kern/uipc_socket.c);
Windows
[SIO_TCP_INFO](https://learn.microsoft.com/en-us/windows/win32/winsock/sio-tcp-info),
[TCP_INFO_v0](https://learn.microsoft.com/en-us/windows/win32/api/mstcpip/ns-mstcpip-tcp_info_v0),
[SetPerTcpConnectionEStats](https://learn.microsoft.com/en-us/windows/win32/api/iphlpapi/nf-iphlpapi-setpertcpconnectionestats),
[TCP_ESTATS_DATA_ROD_v0](https://learn.microsoft.com/en-us/windows/win32/api/tcpestats/ns-tcpestats-tcp_estats_data_rod_v0).
The two macOS interfaces returned equal values in every loopback reading [measured]. Linux and
Windows behavior was read, not run.

Two more limits apply to every row:

- **Loss still causes steps.** These counters follow the cumulative acknowledgement. While a lost
  segment is being resent they stand still, then jump [source: Linux `tcp_snd_una_update`].
- **They count transport bytes.** That includes HTTP headers, the raw command line and any TLS
  overhead, which must be subtracted to get payload.

### Reaching them from Rust

| Path | Can the socket be reached? | New dependency | `unsafe` |
|---|---|---|---|
| Raw TCP, tokio 1.55.0 | Yes: `AsRawFd`/`AsFd` on Unix, `AsRawSocket`/`AsSocket` on Windows | None on Unix (`libc` is already direct). Windows: `windows-sys`, already in `Cargo.lock`, becomes direct | One small block per system |
| HTTP, reqwest 0.12.28 | **No.** The connection type is sealed; `connector_layer` wraps connecting but exposes no socket; a response exposes addresses, not the socket | Not applicable | Not applicable |
| HTTP, hyper or hyper-util directly | Yes: the caller opens the `TcpStream` and can keep its descriptor or wrap its writes | `hyper`, `hyper-util`, `http-body-util` become direct; all are already in `Cargo.lock` | Same block as raw TCP |

- Leaving reqwest for uploads means owning what it does today for this path: TLS setup, custom
  CA, proxy, timeouts and connection reuse. That is the main cost, not the socket call.
- `unsafe_code` is `deny` in both crates. The client already has a few allowed `libc` blocks with
  `SAFETY` comments, so there is a precedent; the Probe has none.
- No ready-made safe accessor for these values was found in tokio 1.55.0, socket2 0.6.7, rustix
  1.1.6 or nix 0.32.0 [source].
- `tcp-info-analogs` 0.1.0 wraps all three systems, but it is new (259 downloads), exposes no
  acknowledged-byte counter, and its optional tokio feature excludes tokio 1.54 and later.
- **Binding defect:** in `libc` 0.2.192 the macOS `tcp_connection_info` declares fifteen one-bit
  flags as separate `u32` fields. It is 176 bytes; the kernel returned 112 [measured].
  `tcpi_snd_sbbytes` comes before the flags and is correct, but `tcpi_txbytes` and later fields are
  not. `SO_NWRITE` avoids the struct.
- The socket must be read before it is dropped. Today an HTTP request cut off at the deadline is
  dropped together with its connection.

## Granularity and cutoff arithmetic

Assumptions [calc]: total rate R split evenly over N streams, steady link, 5 s phase, 20 ms RTT for
size adaptation, 50 ms samples. Payload only.

- Time per confirmation on one stream = size × 8 ÷ (R ÷ N).
- One credit seen in one sample = size × 8 ÷ 0.05 s.
- Most unconfirmed at the cutoff = N × size, because each stream waits for one response at a time.
  With random timing the average is about half of that.

HTTP sizes follow the current rule: start at 200,000 bytes, double under 200 ms, halve over 400 ms,
maximum 2,000,000. Example, 100 Mbit/s over 4 streams: 200,000 bytes take 64 ms, 400,000 take
128 ms, 800,000 take 256 ms, and the size stays there.

### Confirmed in a response, four streams

| Path | R (Mbit/s) | Size (bytes) | Per stream | Average gap, all streams | One credit in a 50 ms sample | Most unconfirmed at cutoff | Share of 5 s |
|---|---|---|---|---|---|---|---|
| HTTP, Probe | 10 | 100,000 | 320 ms | 80 ms | 16 Mbit/s | 400,000 | 6.4% |
| HTTP, Probe | 100 | 800,000 | 256 ms | 64 ms | 128 Mbit/s | 3,200,000 | 5.1% |
| HTTP, Probe | 1,000 | 2,000,000 | 64 ms | 16 ms | 320 Mbit/s | 8,000,000 | 1.3% |
| Raw TCP | 10 | 4,194,304 | 13.4 s | 3.36 s | 671 Mbit/s | 4,152,848 (see below) | 66.4% |
| Raw TCP | 100 | 4,194,304 | 1.34 s | 336 ms | 671 Mbit/s | 16,777,216 | 26.8% |
| Raw TCP | 1,000 | 4,194,304 | 134 ms | 34 ms | 671 Mbit/s | 16,777,216 | 2.7% |

- **Raw at 10 Mbit/s:** 524,288 × 8 ÷ 2.5 Mbit/s = 1.68 s for the first command. The next needs
  13.4 s and cannot finish. Confirmed: 4 × 524,288 = 2,097,152 of 6,250,000 bytes. Divided by the
  full 5 s that reads 3.4 Mbit/s; divided by the 1.68 s at which it was confirmed it reads 10.
- **Average gaps assume that streams are staggered.** If they finish together, the gap is the
  per-stream time and the spike is four times larger.
- **The default 256 MiB cap** ends a 1,000 Mbit/s phase after about 2.15 s. Streams that finish
  their share wait for the last response, so nothing is then left unconfirmed. The 1,000 Mbit/s
  rows apply to timed runs such as `--duration`.

### Confirmed in a response, one stream (`--single`)

| Path | R (Mbit/s) | Size (bytes) | Per confirmation | Most unconfirmed at cutoff | Share of 5 s |
|---|---|---|---|---|---|
| HTTP, Probe | 10 | 400,000 | 320 ms | 400,000 | 6.4% |
| HTTP, Probe | 100 | 2,000,000 | 160 ms | 2,000,000 | 3.2% |
| HTTP, Probe | 1,000 | 2,000,000 | 16 ms | 2,000,000 | 0.3% |
| Raw TCP | 10 | 4,194,304 | 3.36 s | 4,194,304 | 67.1% |
| Raw TCP | 100 | 4,194,304 | 336 ms | 4,194,304 | 6.7% |
| Raw TCP | 1,000 | 4,194,304 | 34 ms | 4,194,304 | 0.7% |

### TCP-acknowledged

A receiver should acknowledge at least every second full segment
([RFC 9293, section 3.8.6.3](https://www.rfc-editor.org/rfc/rfc9293.html)); receivers that merge
segments acknowledge less often. For 2 × 1,448 bytes on one of four streams:

| R (Mbit/s) | Time between acknowledgements | In flight at the cutoff, 20 ms RTT | Share of 5 s |
|---|---|---|---|
| 10 | 9.3 ms | 25,000 bytes | 0.4% |
| 100 | 0.93 ms | 250,000 bytes | 0.4% |
| 1,000 | 0.09 ms | 2,500,000 bytes | 0.4% |

The 50 ms sample is then the limit, not the counter. In flight = R × RTT ÷ 8, so the share is
RTT ÷ phase length: 2% at 100 ms, more if the upload fills a queue and raises the RTT.

### Cost of smaller requests

To confirm each stream every 50 ms, a request would carry 15,625 bytes at 10 Mbit/s, 156,250 at
100 and 1,562,500 at 1,000 (four streams). But each stream then idles for about one RTT per
request: the busy share is time ÷ (time + RTT), so 50 ÷ 70 = 71% at 20 ms. Today's sizes give
94%, 93% and 76% for HTTP and 87% for raw TCP at 1,000 Mbit/s. This simple model matches the
direction of the published gain when raw commands grew from 512 KiB to 4 MiB
([results](../../benchmarks/RESULTS.md#after-the-raw-upload-change)), but does not prove its cause.

## Options and trade-offs

The options can be combined, for example one for the live display and another for the final average.

| Option | HTTP | Raw TCP | Probe | Gains | Costs and risks |
|---|---|---|---|---|---|
| A. Keep counting handed-over bytes | Yes | Yes | Yes | No change | Counts bytes that may never leave the machine; small HTTP requests are credited at their start |
| B. Average from confirmed bytes only | Yes | Yes | Yes | No new dependency or `unsafe`; strongest claim for the Probe | Loses the unconfirmed tail. Dividing by the last confirmation time instead of the phase avoids most of that bias, but shortens the window |
| C. Spread each confirmed request over its own duration | Yes | Yes | Yes | No false zeros or spikes | Hides real stalls inside a request; samples exist only afterwards; poor for raw TCP on slow links |
| D. Wait briefly after the cutoff for the last response | Yes | Yes | Yes | Confirms the tail | Longer run; a 4 MiB command at 2.5 Mbit/s would need up to 13.4 s, so it needs a limit |
| E. Smaller or rate-adapted requests or commands | Yes | Yes | Yes | Finer confirmation; fixes the 10 Mbit/s raw case | Idle time per RTT; more streams or pipelining would offset it, but pipelining is untested on speedtest.net |
| F. Poll TCP counters | Needs hyper directly | Yes | Needs hyper directly | Finest timing, small tail | Proves TCP receipt only; `unsafe` per system; estimate only on Windows; metric differs per system |
| G. Have the Probe report progress | No | No | Yes | True application receipt at any chosen interval | Probe protocol change; its results become less comparable with speedtest.net |

For option G:

- HTTP allows interim 1xx responses to report request progress
  ([RFC 9110, section 15.2](https://www.rfc-editor.org/rfc/rfc9110.html#name-informational-1xx)).
  hyper 1.9.0 delivers them through `hyper::ext::on_informational`. In the loopback test all three
  interim responses arrived through hyper and **none** through reqwest, which drops the request
  extension that carries the callback [measured].
- A second connection could poll a progress endpoint instead, which works with reqwest.
- There is a precedent: M-Lab's ndt7 says servers should send measurements during uploads "to provide
  clients with reliable upload-speed measurements", at most ten per second on average
  ([ndt7 specification](https://github.com/m-lab/ndt-server/blob/b0588be22c01ff09d8d22f0651dce12228c12894/spec/ndt7-protocol.md)).

`speedtest-go` hit the same spike problem. It confirms per request and reports the *cumulative* rate
"to avoid reporting a zero/spike sawtooth"
([data_manager.go](https://github.com/showwin/speedtest-go/blob/0c73bbd689fec957ec15d1516e007ad586a1e68c/speedtest/data_manager.go)).
That smooths the display but gives up independent interval samples, which Netspeed's sustained and
median values need.

## What remains unknown

- Whether live speedtest.net servers send the `upload.php` response only after reading the whole
  body, and what the body contains.
- Whether `<n>` in the raw `OK` line is counted or only echoed, whether it can be lower than
  requested, and when its timestamp is taken.
- Whether speedtest.net servers accept several `UPLOAD` commands in a row before the first `OK`.
- Whether all servers behave alike; the server software and versions vary.
- Whether Windows `BytesOut` includes retransmissions, and how much data Winsock holds beyond
  `BytesInFlight`.
- How large the handed-over lead is on real links. The loopback figures show that it exists, not its
  usual size.
- How often proxies or middleboxes acknowledge on a server's behalf.

The speedtest.net items need a small, approved test against real servers. The Windows items need a
Windows host.
