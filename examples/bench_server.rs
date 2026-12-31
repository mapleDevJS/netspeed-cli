// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Minimal speedtest-compatible server for controlled benchmarks.
//!
//! Serves the endpoints netspeed-cli uses, so it can be measured against a link
//! you control (loopback, LAN, a shaped WAN path) and compared with `iperf3` on
//! the same host. One TCP port speaks both protocols; the first bytes of a
//! connection decide which:
//!
//! - HTTP/1.1: `GET latency.txt`, `GET random<N>x<N>.jpg`, `POST upload.php`
//! - Raw TCP socket protocol: `HI`, `PING`, `DOWNLOAD <n>`, `UPLOAD <n> 0`, `QUIT`
//!
//! It is a benchmark fixture, not a production server: no TLS, no
//! authentication, no limits. Bind it only to an address you trust.
//!
//! ```text
//! cargo run --release --example bench_server -- 127.0.0.1:8080
//! netspeed-cli --server-url http://127.0.0.1:8080 --protocol raw --duration 30s
//! ```
//!
//! With options it slows down, stalls or resets connections, to see how a client reports that.
//! See `--help`.
//!
//! One thread per connection. Serving uses only the standard library; Clap reads the options and
//! Tokio sets the socket option behind `--reset-after`.

use clap::Parser;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::net::TcpSocket;

/// Size of the shared pseudo-random block used for every response body.
const BLOCK: usize = 1 << 20;
/// How long a silent connection stays open: longer than any `netspeed-cli` test phase or timeout.
const SILENCE: Duration = Duration::from_secs(600);

/// Speedtest-compatible server for benchmarks and tests.
#[derive(Debug, Clone, Parser)]
#[command(
    name = "bench_server",
    after_help = "BYTES is a whole number, optionally with K, M or G (powers of 1000). Test data is what \
                  downloads send and uploads receive, added up per connection."
)]
pub struct Options {
    /// Address to listen on
    #[arg(value_name = "ADDR:PORT", default_value = "127.0.0.1:8080")]
    addr: String,

    /// Limit each connection to this many bytes of test data per second, e.g. --rate 1M
    #[arg(long, value_name = "BYTES", value_parser = parse_bytes)]
    rate: Option<u64>,

    /// Stop sending and receiving after this much test data on a connection, but leave the
    /// connection open, e.g. --silent-after 1M
    #[arg(long, value_name = "BYTES", value_parser = parse_bytes)]
    silent_after: Option<u64>,

    /// Reset a connection (TCP RST) after this much test data, e.g. --reset-after 1M
    #[arg(long, value_name = "BYTES", value_parser = parse_bytes, conflicts_with = "silent_after")]
    reset_after: Option<u64>,

    /// Apply the options above only to every Nth connection that carries test data,
    /// e.g. --reset-after 1M --every 2
    #[arg(long, value_name = "N", default_value_t = 1, value_parser = clap::value_parser!(u64).range(1..))]
    every: u64,
}

/// What happens to a connection once it has moved a given amount of test data.
#[derive(Clone, Copy)]
enum Fault {
    Silence,
    Reset,
}

impl Options {
    /// The configured fault and the amount of test data that triggers it.
    fn fault(&self) -> Option<(u64, Fault)> {
        let silence = self.silent_after.map(|limit| (limit, Fault::Silence));
        silence.or(self.reset_after.map(|limit| (limit, Fault::Reset)))
    }
}

/// Parse a byte count such as `1500`, `500K`, `1M` or `2G` (powers of 1000).
fn parse_bytes(text: &str) -> Result<u64, String> {
    let (digits, unit) = match text.char_indices().last() {
        Some((end, 'K' | 'k')) => (&text[..end], 1_000),
        Some((end, 'M' | 'm')) => (&text[..end], 1_000_000),
        Some((end, 'G' | 'g')) => (&text[..end], 1_000_000_000),
        _ => (text, 1),
    };
    digits
        .parse::<u64>()
        .ok()
        .and_then(|count| count.checked_mul(unit))
        .filter(|&count| count > 0)
        .ok_or_else(|| "expected a whole number above 0, such as 1500, 500K, 1M or 2G".to_string())
}

fn main() {
    let options = Options::parse();
    let addr = &options.addr;
    let listener = match TcpListener::bind(addr) {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("bench_server: cannot bind {addr}: {error}");
            std::process::exit(1);
        }
    };
    eprintln!("bench_server listening on {addr} (HTTP and raw TCP on the same port)");
    serve(&listener, options);
}

/// Answer connections until the process ends.
pub fn serve(listener: &TcpListener, options: Options) {
    let options = Arc::new(options);
    let connections = Arc::new(AtomicU64::new(0));
    for stream in listener.incoming().flatten() {
        let data = TestData::new(Arc::clone(&options), Arc::clone(&connections));
        thread::spawn(move || {
            // Connection errors (client closed early, reset) are normal at phase end.
            let _ = handle(stream, data);
        });
    }
}

fn handle(stream: TcpStream, data: TestData) -> io::Result<()> {
    stream.set_nodelay(true)?;
    if sniff_raw(&stream)? {
        raw(stream, data)
    } else {
        http(stream, data)
    }
}

/// Raw clients start with `HI`; HTTP clients start with a method name.
fn sniff_raw(stream: &TcpStream) -> io::Result<bool> {
    let mut head = [0u8; 2];
    for _ in 0..200 {
        let n = stream.peek(&mut head)?;
        if n >= 2 {
            return Ok(&head == b"HI");
        }
        if n == 0 {
            return Ok(false);
        }
        thread::sleep(Duration::from_millis(5));
    }
    Ok(false)
}

fn block() -> &'static [u8] {
    static BLOCK_BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    BLOCK_BYTES.get_or_init(|| {
        // xorshift64: incompressible enough that no layer can shrink it.
        let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
        (0..BLOCK)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state >> 24) as u8
            })
            .collect()
    })
}

fn write_pattern(out: &mut impl Write, mut count: u64) -> io::Result<()> {
    let block = block();
    while count > 0 {
        let take = usize::try_from(count).map_or(BLOCK, |c| c.min(BLOCK));
        out.write_all(&block[..take])?;
        count -= take as u64;
    }
    Ok(())
}

/// The test data of one connection, downloads and uploads together, limited as `Options` asks.
struct TestData {
    options: Arc<Options>,
    /// Connections that have carried test data, counted across the whole server.
    connections: Arc<AtomicU64>,
    /// Whether the options apply to this connection. Decided at its first test data.
    selected: Option<bool>,
    /// Bytes moved so far.
    moved: u64,
    /// When the rate limit allows the next byte.
    next: Instant,
}

impl TestData {
    fn new(options: Arc<Options>, connections: Arc<AtomicU64>) -> Self {
        Self {
            options,
            connections,
            selected: None,
            moved: 0,
            next: Instant::now(),
        }
    }

    /// Number this connection if this is its first test data, and return whether any option
    /// changes how it moves its data.
    fn begin_transfer(&mut self) -> bool {
        let selected = *self.selected.get_or_insert_with(|| {
            let number = self.connections.fetch_add(1, Ordering::Relaxed) + 1;
            number % self.options.every == 0
        });
        selected && (self.options.rate.is_some() || self.options.fault().is_some())
    }

    /// Send `count` bytes of a download.
    fn send(&mut self, out: &mut TcpStream, count: u64) -> io::Result<()> {
        if !self.begin_transfer() {
            return write_pattern(out, count);
        }
        let socket = out.try_clone()?;
        self.transfer(&socket, count, |size| {
            write_pattern(out, size as u64)?;
            Ok(size)
        })
    }

    /// Read and drop `count` bytes of an upload, or fewer if the client closes the connection.
    fn receive(&mut self, reader: &mut BufReader<TcpStream>, count: u64) -> io::Result<()> {
        if !self.begin_transfer() {
            io::copy(&mut reader.by_ref().take(count), &mut io::sink())?;
            return Ok(());
        }
        let mut buffer = vec![0; BLOCK];
        let socket = reader.get_ref().try_clone()?;
        self.transfer(&socket, count, |size| {
            // Once the reader's buffer is empty, bypass it: refilling it would take up to
            // `BLOCK` bytes from the client at once, whatever the limit.
            if reader.buffer().is_empty() {
                reader.get_mut().read(&mut buffer[..size])
            } else {
                reader.read(&mut buffer[..size])
            }
        })
    }

    /// Move `count` bytes in steps. `step` moves at most the given size and returns what it moved.
    fn transfer(
        &mut self,
        socket: &TcpStream,
        mut count: u64,
        mut step: impl FnMut(usize) -> io::Result<usize>,
    ) -> io::Result<()> {
        // 20 steps a second look like a steady flow to the client.
        let largest_step = self
            .options
            .rate
            .map_or(BLOCK as u64, |rate| (rate / 20).clamp(1, BLOCK as u64));
        let fault = self.options.fault();
        while count > 0 {
            let before_fault = fault.map_or(u64::MAX, |(limit, _)| limit - self.moved);
            let moved = step(count.min(largest_step).min(before_fault) as usize)? as u64;
            if moved == 0 {
                break;
            }
            count -= moved;
            self.moved += moved;
            if let Some((_, fault)) = fault.filter(|_| moved == before_fault) {
                match fault {
                    Fault::Silence => thread::sleep(SILENCE),
                    Fault::Reset => {
                        // A reset drops data that is still on its way. Let a fast client read it.
                        thread::sleep(Duration::from_millis(100));
                        // Without lingering, closing the socket resets the connection.
                        TcpSocket::from_std_stream(socket.try_clone()?).set_zero_linger()?;
                    }
                }
                return Err(io::ErrorKind::ConnectionAborted.into());
            }
            self.pace(moved);
        }
        Ok(())
    }

    /// Wait until the rate limit allows more after `moved` bytes.
    fn pace(&mut self, moved: u64) {
        let Some(rate) = self.options.rate else {
            return;
        };
        let now = Instant::now();
        // Catch up after a short delay, but do not save up idle time for a later burst.
        if now.duration_since(self.next) > Duration::from_millis(100) {
            self.next = now;
        }
        self.next += Duration::from_secs_f64(moved as f64 / rate as f64);
        thread::sleep(self.next.saturating_duration_since(now));
    }
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

// ---------------------------------------------------------------------------
// Raw TCP socket protocol
// ---------------------------------------------------------------------------

fn raw(stream: TcpStream, mut data: TestData) -> io::Result<()> {
    let mut reader = BufReader::with_capacity(BLOCK, stream.try_clone()?);
    let mut out = stream;
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            return Ok(());
        }
        let mut words = line.split_whitespace();
        match words.next() {
            Some("HI") => out.write_all(b"HELLO 2.5 (netspeed-cli bench_server)\n")?,
            Some("PING") => out.write_all(format!("PONG {}\n", now_ms()).as_bytes())?,
            Some("DOWNLOAD") => {
                // Exactly <n> bytes: "DOWNLOAD " prefix, filler, trailing newline.
                let n: u64 = words.next().and_then(|w| w.parse().ok()).unwrap_or(0);
                let prefix = b"DOWNLOAD ";
                let head = prefix.len().min(usize::try_from(n).unwrap_or(usize::MAX));
                out.write_all(&prefix[..head])?;
                let rest = n.saturating_sub(head as u64);
                if rest > 0 {
                    data.send(&mut out, rest - 1)?;
                    out.write_all(b"\n")?;
                }
            }
            Some("UPLOAD") => {
                // <total> counts this command line, the payload and its final newline.
                let total: u64 = words.next().and_then(|w| w.parse().ok()).unwrap_or(0);
                let remaining = total.saturating_sub(line.len() as u64);
                data.receive(&mut reader, remaining)?;
                out.write_all(format!("OK {total} {}\n", now_ms()).as_bytes())?;
            }
            Some("QUIT") => return Ok(()),
            Some(_) => out.write_all(b"ERROR unknown command\n")?,
            None => {}
        }
    }
}

// ---------------------------------------------------------------------------
// HTTP/1.1
// ---------------------------------------------------------------------------

fn http(stream: TcpStream, mut data: TestData) -> io::Result<()> {
    let mut reader = BufReader::with_capacity(BLOCK, stream.try_clone()?);
    let mut out = stream;
    loop {
        let mut request_line = String::new();
        if reader.read_line(&mut request_line)? == 0 {
            return Ok(());
        }
        let mut parts = request_line.split_whitespace();
        let method = parts.next().unwrap_or("").to_string();
        let target = parts.next().unwrap_or("/").to_string();

        let mut content_length: u64 = 0;
        let mut chunked = false;
        let mut close = false;
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header)? == 0 {
                return Ok(());
            }
            let header = header.trim_end();
            if header.is_empty() {
                break;
            }
            if let Some((name, value)) = header.split_once(':') {
                let value = value.trim();
                match name.trim().to_ascii_lowercase().as_str() {
                    "content-length" => content_length = value.parse().unwrap_or(0),
                    "transfer-encoding" => chunked = value.to_ascii_lowercase().contains("chunked"),
                    "connection" => close = value.eq_ignore_ascii_case("close"),
                    _ => {}
                }
            }
        }

        let path = target.split('?').next().unwrap_or("/");
        let file = path.rsplit('/').next().unwrap_or("");
        match (method.as_str(), file) {
            ("GET", "latency.txt") => respond(&mut out, 200, "text/plain", b"test=test\n")?,
            ("GET", name) if name.starts_with("random") && name.ends_with(".jpg") => {
                let size = image_size(name);
                head(&mut out, 200, "image/jpeg", size)?;
                data.send(&mut out, size)?;
            }
            ("POST", "upload.php") => {
                if chunked {
                    respond(&mut out, 411, "text/plain", b"length required\n")?;
                    return Ok(());
                }
                data.receive(&mut reader, content_length)?;
                respond(
                    &mut out,
                    200,
                    "text/plain",
                    format!("size={content_length}\n").as_bytes(),
                )?;
            }
            _ => {
                respond(&mut out, 404, "text/plain", b"not found\n")?;
                return Ok(());
            }
        }
        if close {
            return Ok(());
        }
    }
}

/// `random<N>x<N>.jpg` is served as N*N*2 bytes, like the real test images.
fn image_size(name: &str) -> u64 {
    name.trim_start_matches("random")
        .trim_end_matches(".jpg")
        .split('x')
        .next()
        .and_then(|n| n.parse::<u64>().ok())
        .map_or(1 << 20, |n| n.saturating_mul(n).saturating_mul(2))
        .clamp(1, 256 << 20)
}

fn head(out: &mut impl Write, status: u16, content_type: &str, length: u64) -> io::Result<()> {
    let reason = match status {
        200 => "OK",
        404 => "Not Found",
        411 => "Length Required",
        _ => "Error",
    };
    write!(
        out,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {length}\r\n\
         Cache-Control: no-store\r\nConnection: keep-alive\r\n\r\n"
    )
}

fn respond(out: &mut impl Write, status: u16, content_type: &str, body: &[u8]) -> io::Result<()> {
    head(out, status, content_type, body.len() as u64)?;
    out.write_all(body)
}
