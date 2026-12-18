// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Bounded HTTP/1.1 measurement endpoint for `netspeed-cli --probe-url`.
//!
//! The Probe serves the paths the client already measures (`latency.txt`,
//! `random<N>x<N>.jpg`, `upload.php`) plus a small identity document, so a wrong
//! or incompatible endpoint is rejected before any measurement is reported.
//! Every request is bounded: connections, bytes per request, total bytes for the
//! process lifetime, and wall time per request. It speaks plain HTTP and is meant
//! for loopback or a private network; it never listens publicly by default.

use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::io::{
    AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader,
};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;

/// Service name reported by the identity document.
pub const SERVICE_NAME: &str = "netspeed-probe";
/// Probe API version. The client refuses any other value.
pub const API_VERSION: u32 = 1;
/// Path of the identity document.
pub const IDENTITY_PATH: &str = "/netspeed-probe/v1/identity";
/// Probe package version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const MAX_HEAD_BYTES: usize = 8 * 1024;
const IDLE_TIMEOUT: Duration = Duration::from_secs(10);
const CHUNK: usize = 64 * 1024;

/// Server-side bounds. Defaults are documented in `netspeed-probe/README.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Simultaneous TCP connections. Extra connections receive `503` and are closed.
    pub max_connections: usize,
    /// Payload bytes for one request: download body or upload `Content-Length`.
    /// Larger requests receive `413`.
    pub max_request_bytes: u64,
    /// Download plus upload payload bytes for the whole process lifetime.
    /// A request that would exceed it receives `429`; restart the Probe to reset.
    pub max_total_bytes: u64,
    /// Wall-clock limit for one request including its transfer. The connection
    /// is closed when it is exceeded.
    pub request_timeout: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_connections: 8,
            max_request_bytes: 32 * 1024 * 1024,
            max_total_bytes: 2 * 1024 * 1024 * 1024,
            request_timeout: Duration::from_secs(60),
        }
    }
}

/// Refuse a non-loopback bind unless explicitly allowed (private by default).
///
/// # Errors
///
/// Returns a message when `addr` is not a loopback address and `allow_non_loopback` is false.
pub fn check_bind_policy(addr: SocketAddr, allow_non_loopback: bool) -> Result<(), String> {
    if addr.ip().is_loopback() || allow_non_loopback {
        Ok(())
    } else {
        Err(format!(
            "refusing to listen on non-loopback address {addr}; pass --allow-non-loopback only on a trusted private network"
        ))
    }
}

struct State {
    limits: Limits,
    total: AtomicU64,
    identity: String,
}

impl State {
    fn reserve(&self, bytes: u64) -> bool {
        // A compare-exchange loop rather than `fetch_update`, which newer toolchains
        // deprecate in favour of `try_update` that the 1.86 MSRV does not have.
        let mut used = self.total.load(Ordering::SeqCst);
        loop {
            let Some(next) = used
                .checked_add(bytes)
                .filter(|next| *next <= self.limits.max_total_bytes)
            else {
                return false;
            };
            match self
                .total
                .compare_exchange_weak(used, next, Ordering::SeqCst, Ordering::SeqCst)
            {
                Ok(_) => return true,
                Err(actual) => used = actual,
            }
        }
    }
}

/// A bound Probe listener.
pub struct Probe {
    listener: TcpListener,
    state: Arc<State>,
    connections: Arc<Semaphore>,
}

impl Probe {
    /// Bind `addr` with the given limits.
    ///
    /// # Errors
    ///
    /// Returns the bind error.
    pub async fn bind(addr: SocketAddr, limits: Limits) -> io::Result<Self> {
        let listener = TcpListener::bind(addr).await?;
        let identity = format!(
            "{{\"service\":\"{SERVICE_NAME}\",\"api_version\":{API_VERSION},\"version\":\"{VERSION}\",\"limits\":{{\"max_connections\":{},\"max_request_bytes\":{},\"max_total_bytes\":{},\"request_timeout_secs\":{}}}}}\n",
            limits.max_connections,
            limits.max_request_bytes,
            limits.max_total_bytes,
            limits.request_timeout.as_secs()
        );
        Ok(Self {
            listener,
            connections: Arc::new(Semaphore::new(limits.max_connections)),
            state: Arc::new(State {
                limits,
                total: AtomicU64::new(0),
                identity,
            }),
        })
    }

    /// Address the listener is bound to.
    ///
    /// # Errors
    ///
    /// Returns the socket error.
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    /// Serve until `shutdown` completes. In-flight connections are dropped on return.
    ///
    /// # Errors
    ///
    /// Returns an accept error.
    pub async fn serve(self, shutdown: impl Future<Output = ()>) -> io::Result<()> {
        tokio::pin!(shutdown);
        loop {
            tokio::select! {
                () = &mut shutdown => return Ok(()),
                accepted = self.listener.accept() => {
                    let (stream, _) = accepted?;
                    let state = Arc::clone(&self.state);
                    match Arc::clone(&self.connections).try_acquire_owned() {
                        Ok(permit) => {
                            tokio::spawn(async move {
                                serve_connection(stream, &state).await;
                                drop(permit);
                            });
                        }
                        Err(_) => {
                            tokio::spawn(reject_busy(stream));
                        }
                    }
                }
            }
        }
    }
}

async fn reject_busy(mut stream: TcpStream) {
    let _ = tokio::time::timeout(Duration::from_secs(2), async {
        let _ = write_response(&mut stream, 503, "text/plain", b"probe busy\n", true).await;
        let _ = stream.shutdown().await;
    })
    .await;
}

struct Request {
    method: String,
    path: String,
    content_length: Option<u64>,
    chunked: bool,
    close: bool,
}

enum Next {
    KeepAlive,
    Close,
}

async fn serve_connection(stream: TcpStream, state: &State) {
    let _ = stream.set_nodelay(true);
    let (read, mut write) = stream.into_split();
    let mut reader = BufReader::with_capacity(CHUNK, read);
    loop {
        let request = match tokio::time::timeout(IDLE_TIMEOUT, read_head(&mut reader)).await {
            Ok(Ok(Some(request))) => request,
            _ => return,
        };
        let outcome = tokio::time::timeout(
            state.limits.request_timeout,
            handle_request(&request, &mut reader, &mut write, state),
        )
        .await;
        if !matches!(outcome, Ok(Ok(Next::KeepAlive))) {
            return;
        }
    }
}

async fn read_head<R: AsyncBufRead + Unpin>(reader: &mut R) -> io::Result<Option<Request>> {
    let mut used = 0usize;
    let mut line = String::new();
    let first = read_limited_line(reader, &mut line, &mut used).await?;
    if first == 0 {
        return Ok(None);
    }
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_string();
    let target = parts.next().unwrap_or("/");
    let path = target.split('?').next().unwrap_or("/").to_string();
    let mut request = Request {
        method,
        path,
        content_length: None,
        chunked: false,
        close: false,
    };
    loop {
        line.clear();
        if read_limited_line(reader, &mut line, &mut used).await? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let header = line.trim_end();
        if header.is_empty() {
            return Ok(Some(request));
        }
        if let Some((name, value)) = header.split_once(':') {
            let value = value.trim();
            match name.trim().to_ascii_lowercase().as_str() {
                "content-length" => request.content_length = value.parse().ok(),
                "transfer-encoding" => {
                    request.chunked = value.to_ascii_lowercase().contains("chunked");
                }
                "connection" => request.close = value.eq_ignore_ascii_case("close"),
                _ => {}
            }
        }
    }
}

async fn read_limited_line<R: AsyncBufRead + Unpin>(
    reader: &mut R,
    line: &mut String,
    used: &mut usize,
) -> io::Result<usize> {
    let remaining = MAX_HEAD_BYTES.saturating_sub(*used) as u64;
    let n = (&mut *reader).take(remaining).read_line(line).await?;
    *used += n;
    if n > 0 && !line.ends_with('\n') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "request head too large",
        ));
    }
    Ok(n)
}

async fn handle_request<R, W>(
    request: &Request,
    reader: &mut R,
    writer: &mut W,
    state: &State,
) -> io::Result<Next>
where
    R: AsyncBufRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let keep = if request.close {
        Next::Close
    } else {
        Next::KeepAlive
    };
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", IDENTITY_PATH) => {
            write_response(
                writer,
                200,
                "application/json",
                state.identity.as_bytes(),
                request.close,
            )
            .await?;
            Ok(keep)
        }
        ("GET", "/latency.txt") => {
            write_response(writer, 200, "text/plain", b"test=test\n", request.close).await?;
            Ok(keep)
        }
        ("GET", path) if download_size(path).is_some() => {
            let size = download_size(path).unwrap_or_default();
            if size > state.limits.max_request_bytes {
                return reject(writer, 413, b"request exceeds per-request byte limit\n").await;
            }
            if !state.reserve(size) {
                return reject(writer, 429, b"probe traffic cap reached\n").await;
            }
            write_head(writer, 200, "image/jpeg", size, request.close).await?;
            write_pattern(writer, size).await?;
            writer.flush().await?;
            Ok(keep)
        }
        ("POST", "/upload.php") => {
            if request.chunked || request.content_length.is_none() {
                return reject(writer, 411, b"content-length required\n").await;
            }
            let length = request.content_length.unwrap_or_default();
            if length > state.limits.max_request_bytes {
                return reject(writer, 413, b"request exceeds per-request byte limit\n").await;
            }
            if !state.reserve(length) {
                return reject(writer, 429, b"probe traffic cap reached\n").await;
            }
            let received =
                tokio::io::copy(&mut (&mut *reader).take(length), &mut tokio::io::sink()).await?;
            if received != length {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            let body = format!("size={length}\n");
            write_response(writer, 200, "text/plain", body.as_bytes(), request.close).await?;
            Ok(keep)
        }
        _ => reject(writer, 404, b"not found\n").await,
    }
}

async fn reject<W: AsyncWrite + Unpin>(
    writer: &mut W,
    status: u16,
    body: &[u8],
) -> io::Result<Next> {
    write_response(writer, status, "text/plain", body, true).await?;
    Ok(Next::Close)
}

/// `random<N>x<N>.jpg` is `N * N * 2` bytes, like the files the client expects.
fn download_size(path: &str) -> Option<u64> {
    let name = path.strip_prefix("/random")?.strip_suffix(".jpg")?;
    let (width, height) = name.split_once('x')?;
    let width: u64 = width.parse().ok()?;
    (width > 0 && height.parse::<u64>().ok()? == width)
        .then(|| width.saturating_mul(width).saturating_mul(2))
}

fn pattern() -> &'static [u8] {
    static BLOCK: OnceLock<Vec<u8>> = OnceLock::new();
    BLOCK.get_or_init(|| {
        // xorshift64: incompressible enough that no layer can shrink it.
        let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
        (0..CHUNK)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state >> 24) as u8
            })
            .collect()
    })
}

async fn write_pattern<W: AsyncWrite + Unpin>(writer: &mut W, mut count: u64) -> io::Result<()> {
    let block = pattern();
    while count > 0 {
        let take = usize::try_from(count).map_or(CHUNK, |c| c.min(CHUNK));
        writer.write_all(&block[..take]).await?;
        count -= take as u64;
    }
    Ok(())
}

async fn write_head<W: AsyncWrite + Unpin>(
    writer: &mut W,
    status: u16,
    content_type: &str,
    length: u64,
    close: bool,
) -> io::Result<()> {
    let reason = match status {
        200 => "OK",
        404 => "Not Found",
        411 => "Length Required",
        413 => "Payload Too Large",
        429 => "Too Many Requests",
        503 => "Service Unavailable",
        _ => "Error",
    };
    let connection = if close { "close" } else { "keep-alive" };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {length}\r\nCache-Control: no-store\r\nConnection: {connection}\r\n\r\n"
    );
    writer.write_all(head.as_bytes()).await
}

async fn write_response<W: AsyncWrite + Unpin>(
    writer: &mut W,
    status: u16,
    content_type: &str,
    body: &[u8],
    close: bool,
) -> io::Result<()> {
    write_head(writer, status, content_type, body.len() as u64, close).await?;
    writer.write_all(body).await?;
    writer.flush().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_size_matches_speedtest_file_names() {
        assert_eq!(download_size("/random2000x2000.jpg"), Some(8_000_000));
        assert_eq!(download_size("/random4000x4000.jpg"), Some(32_000_000));
        assert_eq!(download_size("/random0x0.jpg"), None);
        assert_eq!(download_size("/random2000x3000.jpg"), None);
        assert_eq!(download_size("/other.jpg"), None);
    }

    #[test]
    fn bind_policy_is_private_by_default() {
        let loopback: SocketAddr = "127.0.0.1:0".parse().unwrap();
        let public: SocketAddr = "0.0.0.0:0".parse().unwrap();
        assert!(check_bind_policy(loopback, false).is_ok());
        assert!(check_bind_policy(public, false).is_err());
        assert!(check_bind_policy(public, true).is_ok());
    }

    #[test]
    fn total_cap_reserves_atomically() {
        let state = State {
            limits: Limits {
                max_total_bytes: 10,
                ..Limits::default()
            },
            total: AtomicU64::new(0),
            identity: String::new(),
        };
        assert!(state.reserve(6));
        assert!(!state.reserve(5));
        assert!(state.reserve(4));
        assert!(!state.reserve(1));
    }
}
