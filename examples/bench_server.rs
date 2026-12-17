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
//! Standard library only, one thread per connection.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Size of the shared pseudo-random block used for every response body.
const BLOCK: usize = 1 << 20;

fn main() {
    let addr = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:8080".to_string());
    if addr == "--help" || addr == "-h" {
        eprintln!("usage: bench_server [ADDR:PORT]   (default 127.0.0.1:8080)");
        return;
    }
    let listener = match TcpListener::bind(&addr) {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("bench_server: cannot bind {addr}: {error}");
            std::process::exit(1);
        }
    };
    eprintln!("bench_server listening on {addr} (HTTP and raw TCP on the same port)");
    for stream in listener.incoming().flatten() {
        thread::spawn(move || {
            // Connection errors (client closed early, reset) are normal at phase end.
            let _ = handle(stream);
        });
    }
}

fn handle(stream: TcpStream) -> io::Result<()> {
    stream.set_nodelay(true)?;
    if sniff_raw(&stream)? {
        raw(stream)
    } else {
        http(stream)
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

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

// ---------------------------------------------------------------------------
// Raw TCP socket protocol
// ---------------------------------------------------------------------------

fn raw(stream: TcpStream) -> io::Result<()> {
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
                    write_pattern(&mut out, rest - 1)?;
                    out.write_all(b"\n")?;
                }
            }
            Some("UPLOAD") => {
                // <total> counts this command line, the payload and its final newline.
                let total: u64 = words.next().and_then(|w| w.parse().ok()).unwrap_or(0);
                let remaining = total.saturating_sub(line.len() as u64);
                io::copy(&mut reader.by_ref().take(remaining), &mut io::sink())?;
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

fn http(stream: TcpStream) -> io::Result<()> {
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
                write_pattern(&mut out, size)?;
            }
            ("POST", "upload.php") => {
                if chunked {
                    respond(&mut out, 411, "text/plain", b"length required\n")?;
                    return Ok(());
                }
                io::copy(&mut reader.by_ref().take(content_length), &mut io::sink())?;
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
