// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Transport abstraction for speed test data transfer.
//!
//! Provides a unified interface for different transport protocols:
//! - HTTP (default, `reqwest`, compatible with all servers)
//! - Raw TCP (Speedtest.net socket protocol on port 8080: `HI`/`HELLO`,
//!   `PING`/`PONG`, `DOWNLOAD <n>`, `UPLOAD <n> 0`, `QUIT`)
//! - Auto (raw TCP first, HTTP fallback with a visible warning)

use crate::bandwidth_loop::{BandwidthResult, LoopState, run_concurrent_streams};
use crate::error::Error;
use crate::progress::Tracker;
use crate::types::Server;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// Default measurement byte cap (256 MiB) preserved from the original release.
pub const DEFAULT_MEASUREMENT_BYTES: u64 = 256 * 1024 * 1024;
/// Default warm-up byte budget per phase (16 MiB).
pub const DEFAULT_WARMUP_BYTES: u64 = 16 * 1024 * 1024;
/// Stall limit for HTTP downloads when the caller sets none; the `--timeout` default.
pub const DEFAULT_STALL_TIMEOUT: Duration = Duration::from_secs(10);
/// Hard safety timeout for `--unlimited-bytes` phases.
pub const UNLIMITED_SAFETY_TIMEOUT: Duration = Duration::from_secs(120);
/// Maximum wall-clock measurement time, including duration-based runs.
pub const MAX_MEASUREMENT_DURATION: Duration = UNLIMITED_SAFETY_TIMEOUT;

/// Why a measurement phase ended. Serialized in JSON/JSONL output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminationReason {
    /// Byte cap reached (`MaxBytes` policy).
    MaxBytes,
    /// Configured duration (or the default 5 s phase deadline) elapsed.
    Duration,
    /// Hard safety timeout elapsed (unlimited-bytes runs).
    SafetyTimeout,
}

/// Termination policy for a measurement phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminationPolicy {
    /// Terminate after transferring at most this many bytes (current behavior).
    /// The phase deadline (`measurement_duration`, default 5 s) also applies.
    MaxBytes(u64),
    /// Terminate after a fixed wall-clock duration, regardless of bytes.
    Duration(Duration),
    /// No byte cap; rely on a hard safety timeout.
    Unlimited,
}

impl TerminationPolicy {
    /// Returns the hard safety timeout that should never be exceeded.
    #[must_use]
    pub fn safety_timeout(&self) -> Duration {
        match self {
            TerminationPolicy::MaxBytes(_) => Duration::from_secs(30),
            TerminationPolicy::Duration(_) => MAX_MEASUREMENT_DURATION,
            TerminationPolicy::Unlimited => UNLIMITED_SAFETY_TIMEOUT,
        }
    }

    /// Byte cap implied by this policy (`u64::MAX` when uncapped).
    #[must_use]
    pub fn measurement_bytes(&self) -> u64 {
        match self {
            TerminationPolicy::MaxBytes(n) => *n,
            TerminationPolicy::Duration(_) | TerminationPolicy::Unlimited => u64::MAX,
        }
    }

    /// Phase deadline implied by this policy when no explicit deadline is given.
    #[must_use]
    pub fn measurement_duration(&self) -> Duration {
        match self {
            TerminationPolicy::MaxBytes(_) => Duration::from_secs(5),
            TerminationPolicy::Duration(d) => (*d).min(MAX_MEASUREMENT_DURATION),
            TerminationPolicy::Unlimited => UNLIMITED_SAFETY_TIMEOUT,
        }
    }

    /// Determine why a finished phase ended.
    ///
    /// `total_bytes` is compared against the byte cap (allowing the small
    /// shortfall from dividing the cap across streams); otherwise the safety
    /// timeout wins over the plain duration deadline.
    #[must_use]
    pub fn termination_reason_for(
        &self,
        total_bytes: u64,
        elapsed: Duration,
        streams: usize,
    ) -> TerminationReason {
        if let TerminationPolicy::MaxBytes(cap) = self {
            let allowance = streams.saturating_sub(1) as u64;
            if total_bytes >= cap.saturating_sub(allowance) {
                return TerminationReason::MaxBytes;
            }
        }
        if elapsed >= self.safety_timeout() {
            return TerminationReason::SafetyTimeout;
        }
        TerminationReason::Duration
    }
}

/// Configuration for a transfer phase.
#[derive(Debug, Clone)]
pub struct TransferConfig {
    pub warmup_duration: Duration,
    pub measurement_duration: Duration,
    pub warmup_bytes: u64,
    /// Effective measurement byte budget (`u64::MAX` = uncapped).
    pub measurement_bytes: u64,
    pub streams: usize,
    pub termination_policy: TerminationPolicy,
    /// Initial upload payload size for HTTP uploads.
    pub upload_initial_payload: usize,
    /// Maximum upload payload size for HTTP uploads.
    pub upload_max_payload: usize,
    /// Longest wait for data from the server before an HTTP download stream fails.
    pub stall_timeout: Duration,
}

impl TransferConfig {
    /// Build a config from a termination policy with default warm-up limits.
    #[must_use]
    pub fn from_policy(streams: usize, termination_policy: TerminationPolicy) -> Self {
        Self {
            warmup_duration: Duration::from_secs(1),
            measurement_duration: termination_policy.measurement_duration(),
            warmup_bytes: DEFAULT_WARMUP_BYTES,
            measurement_bytes: termination_policy.measurement_bytes(),
            streams: streams.max(1),
            termination_policy,
            upload_initial_payload: crate::test_config::TestConfig::default().upload_payload_bytes,
            upload_max_payload: crate::upload::UPLOAD_PAYLOAD.len(),
            stall_timeout: DEFAULT_STALL_TIMEOUT,
        }
    }

    /// Build a config with explicit phase limits (used by the legacy
    /// `DownloadConfig`/`UploadConfig` wrappers).
    #[must_use]
    pub fn with_limits(
        streams: usize,
        termination_policy: TerminationPolicy,
        measurement_duration: Duration,
        measurement_bytes: u64,
        warmup_duration: Duration,
        warmup_bytes: u64,
    ) -> Self {
        let mut config = Self::from_policy(streams, termination_policy);
        config.measurement_duration = measurement_duration;
        config.measurement_bytes = measurement_bytes;
        config.warmup_duration = warmup_duration;
        config.warmup_bytes = warmup_bytes;
        config
    }

    /// Why a phase run under this config ended.
    #[must_use]
    pub fn termination_reason(&self, result: &BandwidthResult) -> TerminationReason {
        self.termination_policy.termination_reason_for(
            result.total_bytes,
            Duration::from_secs_f64(result.duration_secs),
            self.streams,
        )
    }
}

impl Default for TransferConfig {
    fn default() -> Self {
        Self::from_policy(
            crate::test_config::TestConfig::default().stream_count,
            TerminationPolicy::MaxBytes(DEFAULT_MEASUREMENT_BYTES),
        )
    }
}

/// Trait for transport implementations.
#[async_trait]
pub trait TransferTransport: Send + Sync {
    /// Perform the download measurement phase.
    async fn download(
        &self,
        server: &Server,
        config: &TransferConfig,
        progress: Arc<Tracker>,
        sample_interval_ms: u64,
    ) -> Result<BandwidthResult, Error>;

    /// Perform the upload measurement phase.
    async fn upload(
        &self,
        server: &Server,
        config: &TransferConfig,
        progress: Arc<Tracker>,
        sample_interval_ms: u64,
    ) -> Result<BandwidthResult, Error>;

    /// Returns the transport identifier for JSON output.
    fn transport_id(&self) -> &'static str;

    /// Check if the transport is available for the given server.
    async fn check_availability(&self, server: &Server) -> Result<(), Error>;
}

/// HTTP transport using reqwest (default behavior).
pub struct HttpTransport {
    client: reqwest::Client,
}

impl HttpTransport {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }
}

#[async_trait]
impl TransferTransport for HttpTransport {
    async fn download(
        &self,
        server: &Server,
        config: &TransferConfig,
        progress: Arc<Tracker>,
        sample_interval_ms: u64,
    ) -> Result<BandwidthResult, Error> {
        let single = config.streams == 1;
        crate::download::run_with_transport(
            &self.client,
            server,
            single,
            progress,
            config,
            sample_interval_ms,
        )
        .await
    }

    async fn upload(
        &self,
        server: &Server,
        config: &TransferConfig,
        progress: Arc<Tracker>,
        sample_interval_ms: u64,
    ) -> Result<BandwidthResult, Error> {
        let single = config.streams == 1;
        crate::upload::run_with_transport(
            &self.client,
            server,
            single,
            progress,
            config,
            sample_interval_ms,
        )
        .await
    }

    fn transport_id(&self) -> &'static str {
        "http"
    }

    async fn check_availability(&self, _server: &Server) -> Result<(), Error> {
        Ok(())
    }
}

/// Raw TCP endpoint (`host`, `port`) for a server URL.
///
/// Keeps an explicit port from the server URL (the speedtest.net feed
/// publishes `:8080`); otherwise defaults to port 8080.
pub fn raw_endpoint_from_url(url: &str) -> Result<(String, u16), Error> {
    let parsed =
        url::Url::parse(url).map_err(|e| Error::context(format!("Invalid server URL: {e}")))?;
    let host = parsed
        .host_str()
        .ok_or_else(|| Error::context("No host in server URL"))?;
    let port = parsed.port().unwrap_or(8080);
    Ok((host.to_string(), port))
}

/// Bytes requested per `DOWNLOAD` command on one raw stream. Larger commands mean fewer
/// request round trips per stream. Safe on slow links, unlike upload: reads are
/// deadline-bounded and counted as they arrive, so one command never has to finish.
const RAW_DOWNLOAD_CHUNK: u64 = 4 * 1024 * 1024;
/// Payload bytes of the first `UPLOAD` command on a raw stream. Kept small so a slow
/// link still completes one command (and is not reported as a failed upload) before
/// the phase deadline.
const RAW_UPLOAD_FIRST_CHUNK: u64 = 512 * 1024;
/// Payload bytes per `UPLOAD` command after the first. Each command waits for the
/// server's `OK`, so small commands leave a fast link idle between them.
const RAW_UPLOAD_CHUNK: u64 = 4 * 1024 * 1024;
/// Slice size for raw upload writes. Bytes are counted per slice, so this also sets
/// the granularity of throughput samples; keep it small relative to the sample interval.
const RAW_WRITE_SLICE: usize = 64 * 1024;

/// Raw TCP transport using the Speedtest.net socket protocol on port 8080.
pub struct RawTcpTransport;

impl RawTcpTransport {
    pub fn new() -> Self {
        Self
    }

    fn endpoint(server: &Server) -> Result<(String, u16), Error> {
        raw_endpoint_from_url(&server.url)
    }

    async fn connect(
        endpoint: &(String, u16),
        probe: bool,
    ) -> Result<tokio::net::TcpStream, Error> {
        let (host, port) = endpoint;
        let mut stream = tokio::time::timeout(
            Duration::from_secs(10),
            tokio::net::TcpStream::connect((host.as_str(), *port)),
        )
        .await
        .map_err(|_| {
            Error::context(format!(
                "raw TCP transport: connection timeout to {host}:{port} (port 8080)"
            ))
        })?
        .map_err(|e| {
            Error::context(format!(
                "raw TCP transport: failed to connect to {host}:{port} on port 8080: {e}"
            ))
        })?;
        // HI -> HELLO
        stream
            .write_all(b"HI\n")
            .await
            .map_err(|e| Error::context(format!("raw TCP handshake failed: {e}")))?;
        let hello = read_line(&mut stream, Duration::from_secs(10)).await?;
        if !hello.starts_with("HELLO") {
            return Err(Error::context(format!(
                "raw TCP handshake failed: unexpected response '{hello}' (expected HELLO)"
            )));
        }
        if probe {
            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis());
            stream
                .write_all(format!("PING {ts}\n").as_bytes())
                .await
                .map_err(|e| Error::context(format!("raw TCP PING failed: {e}")))?;
            let pong = read_line(&mut stream, Duration::from_secs(10)).await?;
            if !pong.starts_with("PONG") {
                return Err(Error::context(format!(
                    "raw TCP PING failed: unexpected response '{pong}' (expected PONG)"
                )));
            }
        }
        Ok(stream)
    }

    /// Open and handshake one connection per measurement stream before the clock starts, so
    /// connection setup is not counted in the measured window or its deadline.
    async fn connect_all(
        endpoint: &(String, u16),
        streams: usize,
    ) -> Result<Vec<Option<tokio::net::TcpStream>>, Error> {
        let connections =
            futures::future::try_join_all((0..streams).map(|_| Self::connect(endpoint, false)))
                .await?;
        Ok(connections.into_iter().map(Some).collect())
    }

    async fn quit(stream: &mut tokio::net::TcpStream) {
        let _ = tokio::time::timeout(Duration::from_secs(2), stream.write_all(b"QUIT\n")).await;
    }

    async fn download(
        &self,
        server: &Server,
        config: &TransferConfig,
        progress: Arc<Tracker>,
        _sample_interval_ms: u64,
    ) -> Result<BandwidthResult, Error> {
        let endpoint = Self::endpoint(server)?;
        let streams = config.streams.max(1);
        // Warm-up on throwaway connections (excluded from measurement).
        let warmup_deadline = tokio::time::Instant::now() + config.warmup_duration;
        let warmup_budget = config.warmup_bytes / streams as u64;
        futures::future::try_join_all((0..streams).map(|_| {
            let endpoint = endpoint.clone();
            async move {
                let mut stream = Self::connect(&endpoint, false).await?;
                let result = warmup_download(&mut stream, warmup_deadline, warmup_budget).await;
                Self::quit(&mut stream).await;
                result
            }
        }))
        .await?;

        // Connect before the measurement clock and deadline start (see `connect_all`).
        let mut connections = Self::connect_all(&endpoint, streams).await?;
        let deadline = tokio::time::Instant::now() + config.measurement_duration;
        let budget = config.measurement_bytes / streams as u64;
        let mut result = run_concurrent_streams(
            config.measurement_bytes,
            streams,
            progress,
            "download",
            |i, state, interval| {
                let connection = connections[i].take();
                tokio::spawn(async move {
                    let mut stream = connection.ok_or_else(|| {
                        Error::context("raw TCP transport: measurement connection missing")
                    })?;
                    let result =
                        measurement_download(&mut stream, deadline, budget, &state, interval).await;
                    Self::quit(&mut stream).await;
                    result
                })
            },
        )
        .await?;
        result.transport = "raw_tcp";
        result.termination_reason = config.termination_reason(&result);
        Ok(result)
    }

    async fn upload(
        &self,
        server: &Server,
        config: &TransferConfig,
        progress: Arc<Tracker>,
        _sample_interval_ms: u64,
    ) -> Result<BandwidthResult, Error> {
        let endpoint = Self::endpoint(server)?;
        let streams = config.streams.max(1);
        let warmup_deadline = tokio::time::Instant::now() + config.warmup_duration;
        let warmup_budget = config.warmup_bytes / streams as u64;
        futures::future::try_join_all((0..streams).map(|_| {
            let endpoint = endpoint.clone();
            async move {
                let mut stream = Self::connect(&endpoint, false).await?;
                let result = warmup_upload(&mut stream, warmup_deadline, warmup_budget).await;
                Self::quit(&mut stream).await;
                result
            }
        }))
        .await?;

        // Connect before the measurement clock and deadline start (see `connect_all`).
        let mut connections = Self::connect_all(&endpoint, streams).await?;
        let deadline = tokio::time::Instant::now() + config.measurement_duration;
        let budget = config.measurement_bytes / streams as u64;
        let mut result = run_concurrent_streams(
            config.measurement_bytes,
            streams,
            progress,
            "upload",
            |i, state, interval| {
                let connection = connections[i].take();
                tokio::spawn(async move {
                    let mut stream = connection.ok_or_else(|| {
                        Error::context("raw TCP transport: measurement connection missing")
                    })?;
                    let result =
                        measurement_upload(&mut stream, deadline, budget, &state, interval).await;
                    Self::quit(&mut stream).await;
                    result
                })
            },
        )
        .await?;
        result.transport = "raw_tcp";
        result.termination_reason = config.termination_reason(&result);
        Ok(result)
    }
}

impl Default for RawTcpTransport {
    fn default() -> Self {
        Self
    }
}

/// Read one response line, waiting at most `timeout` for all of it.
async fn read_line(stream: &mut tokio::net::TcpStream, timeout: Duration) -> Result<String, Error> {
    tokio::time::timeout(timeout, read_response_line(stream))
        .await
        .map_err(|_| Error::context("raw TCP transport: timed out reading response line"))?
}

/// Read one `\n`-terminated line byte-by-byte (handshake/ack lines are short;
/// buffered reads could over-consume bulk transfer bytes that follow).
async fn read_response_line(stream: &mut (impl AsyncRead + Unpin)) -> Result<String, Error> {
    let mut line = Vec::with_capacity(64);
    let mut byte = [0u8; 1];
    loop {
        let n = stream
            .read(&mut byte)
            .await
            .map_err(|e| Error::context(format!("raw TCP transport: read error: {e}")))?;
        if n == 0 {
            return Err(Error::context(
                "raw TCP transport: connection closed while reading response line",
            ));
        }
        if byte[0] == b'\n' {
            break;
        }
        line.push(byte[0]);
        if line.len() > 8192 {
            return Err(Error::context("raw TCP transport: response line too long"));
        }
    }
    Ok(String::from_utf8_lossy(&line)
        .trim_end_matches('\r')
        .to_string())
}

async fn warmup_download(
    stream: &mut tokio::net::TcpStream,
    deadline: tokio::time::Instant,
    budget: u64,
) -> Result<(), Error> {
    let mut received: u64 = 0;
    let mut buf = vec![0u8; 256 * 1024];
    while received < budget && tokio::time::Instant::now() < deadline {
        let chunk = RAW_DOWNLOAD_CHUNK.min(budget - received);
        if tokio::time::timeout_at(
            deadline,
            stream.write_all(format!("DOWNLOAD {chunk}\n").as_bytes()),
        )
        .await
        .is_err()
        {
            break;
        }
        let mut remaining = chunk;
        while remaining > 0 {
            let want = buf.len().min(remaining as usize);
            match tokio::time::timeout_at(deadline, stream.read(&mut buf[..want])).await {
                Ok(Ok(0)) | Err(_) => {
                    remaining = 0;
                    received = budget;
                }
                Ok(Ok(n)) => {
                    remaining -= n as u64;
                    received += n as u64;
                }
                Ok(Err(_)) => {
                    remaining = 0;
                    received = budget;
                }
            }
        }
    }
    Ok(())
}

async fn measurement_download<S>(
    stream: &mut S,
    deadline: tokio::time::Instant,
    budget: u64,
    state: &LoopState,
    interval: u64,
) -> Result<(), Error>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut received: u64 = 0;
    let mut buf = vec![0u8; 256 * 1024];
    let transfer = async {
        while received < budget && tokio::time::Instant::now() < deadline {
            let chunk = RAW_DOWNLOAD_CHUNK.min(budget - received);
            stream
                .write_all(format!("DOWNLOAD {chunk}\n").as_bytes())
                .await
                .map_err(|e| {
                    Error::DownloadFailure(format!("raw TCP download write error: {e}"))
                })?;
            let mut remaining = chunk;
            while remaining > 0 {
                let want = buf.len().min(remaining as usize);
                let n = stream.read(&mut buf[..want]).await.map_err(|e| {
                    Error::DownloadFailure(format!("raw TCP download read error: {e}"))
                })? as u64;
                if n == 0 {
                    return Err(Error::DownloadFailure(
                        "raw TCP download: the server closed the connection early".into(),
                    ));
                }
                remaining -= n;
                received += n;
                state.record_bytes(n, interval);
            }
        }
        Ok(())
    };
    // Reaching the deadline is a normal end. Anything else that stops the transfer is a failure,
    // even if data already arrived.
    if let Ok(result) = tokio::time::timeout_at(deadline, transfer).await {
        result?;
    }
    if received == 0 {
        return Err(Error::DownloadFailure(
            "raw TCP download: no data received before the deadline".into(),
        ));
    }
    Ok(())
}

/// Declared `UPLOAD <total> 0` size for a payload of `payload_len` bytes.
/// The declared total counts the command line, its newline, the payload,
/// and the payload's final newline.
fn upload_declared_total(payload_len: u64) -> (u64, String) {
    let mut total = payload_len + 32;
    loop {
        let command = format!("UPLOAD {total} 0\n");
        let computed = payload_len + command.len() as u64 + 1;
        if computed == total {
            return (total, command);
        }
        total = computed;
    }
}

/// Payload size of the next `UPLOAD` command given how many bytes this stream has
/// already completed, never exceeding the stream's remaining `budget`.
fn next_upload_chunk(sent: u64, budget: u64) -> u64 {
    let size = if sent == 0 {
        RAW_UPLOAD_FIRST_CHUNK
    } else {
        RAW_UPLOAD_CHUNK
    };
    size.min(budget.saturating_sub(sent))
}

/// Send one `UPLOAD` command with its payload and wait for the server's confirmation.
/// Callers bound it with the phase deadline.
async fn send_upload_block(
    stream: &mut tokio::net::TcpStream,
    payload_len: u64,
    state: Option<(&LoopState, u64)>,
) -> Result<(), Error> {
    let write_error =
        |e: std::io::Error| Error::UploadFailure(format!("raw TCP upload write error: {e}"));
    let (mut reader, mut writer) = stream.split();
    let send = async {
        let (_total, command) = upload_declared_total(payload_len);
        writer
            .write_all(command.as_bytes())
            .await
            .map_err(write_error)?;
        let payload = crate::upload::UPLOAD_PAYLOAD.clone();
        let mut sent: u64 = 0;
        while sent < payload_len {
            let slice_len = RAW_WRITE_SLICE.min((payload_len - sent) as usize);
            let offset = (sent as usize) % payload.len();
            let take = slice_len.min(payload.len() - offset);
            let slice = payload.slice(offset..offset + take);
            writer.write_all(&slice).await.map_err(write_error)?;
            sent += take as u64;
            if let Some((state, interval)) = state {
                state.record_bytes(take as u64, interval);
            }
        }
        writer.write_all(b"\n").await.map_err(write_error)
    };
    // Server confirms with "OK <total> <timestamp>".
    let confirmation = async {
        let ack = read_response_line(&mut reader)
            .await
            .map_err(|e| Error::UploadFailure(e.to_string()))?;
        if ack.starts_with("OK") {
            Ok(())
        } else {
            Err(Error::UploadFailure(format!(
                "raw TCP upload: unexpected acknowledgement '{ack}' (expected OK)"
            )))
        }
    };
    // Read while sending: a server that refused the upload or closed its side may leave the
    // payload stuck, and the deadline would then pass for a normal end.
    tokio::try_join!(send, confirmation)?;
    Ok(())
}

async fn warmup_upload(
    stream: &mut tokio::net::TcpStream,
    deadline: tokio::time::Instant,
    budget: u64,
) -> Result<(), Error> {
    let mut sent: u64 = 0;
    while sent < budget && tokio::time::Instant::now() < deadline {
        let chunk = next_upload_chunk(sent, budget);
        match tokio::time::timeout_at(deadline, send_upload_block(stream, chunk, None)).await {
            Ok(Ok(())) => sent += chunk,
            _ => break,
        }
    }
    Ok(())
}

async fn measurement_upload(
    stream: &mut tokio::net::TcpStream,
    deadline: tokio::time::Instant,
    budget: u64,
    state: &LoopState,
    interval: u64,
) -> Result<(), Error> {
    let mut sent: u64 = 0;
    while sent < budget && tokio::time::Instant::now() < deadline {
        let chunk = next_upload_chunk(sent, budget);
        let block = send_upload_block(stream, chunk, Some((state, interval)));
        // As in `measurement_download`, only the deadline is a normal end.
        match tokio::time::timeout_at(deadline, block).await {
            Ok(result) => result?,
            Err(_) => break,
        }
        sent += chunk;
    }
    if sent == 0 {
        return Err(Error::UploadFailure(
            "raw TCP upload: no upload completed before the deadline".into(),
        ));
    }
    Ok(())
}

#[async_trait]
impl TransferTransport for RawTcpTransport {
    async fn download(
        &self,
        server: &Server,
        config: &TransferConfig,
        progress: Arc<Tracker>,
        sample_interval_ms: u64,
    ) -> Result<BandwidthResult, Error> {
        self.download(server, config, progress, sample_interval_ms)
            .await
    }

    async fn upload(
        &self,
        server: &Server,
        config: &TransferConfig,
        progress: Arc<Tracker>,
        sample_interval_ms: u64,
    ) -> Result<BandwidthResult, Error> {
        self.upload(server, config, progress, sample_interval_ms)
            .await
    }

    fn transport_id(&self) -> &'static str {
        "raw_tcp"
    }

    async fn check_availability(&self, server: &Server) -> Result<(), Error> {
        let endpoint = Self::endpoint(server)?;
        let mut stream = Self::connect(&endpoint, true).await?;
        Self::quit(&mut stream).await;
        Ok(())
    }
}

fn http_fallback_warning(reason: &Error) -> String {
    format!("Warning: raw TCP transport unavailable ({reason}); falling back to HTTP")
}

/// Auto transport that tries raw first, falls back to HTTP with a warning.
pub struct AutoTransport {
    http: HttpTransport,
    raw: RawTcpTransport,
}

impl AutoTransport {
    pub fn new(client: reqwest::Client) -> Self {
        Self {
            http: HttpTransport::new(client),
            raw: RawTcpTransport::new(),
        }
    }
}

#[async_trait]
impl TransferTransport for AutoTransport {
    async fn download(
        &self,
        server: &Server,
        config: &TransferConfig,
        progress: Arc<Tracker>,
        sample_interval_ms: u64,
    ) -> Result<BandwidthResult, Error> {
        match self.raw.check_availability(server).await {
            Ok(()) => {
                self.raw
                    .download(server, config, progress, sample_interval_ms)
                    .await
            }
            Err(e) => {
                progress.warning(&http_fallback_warning(&e));
                self.http
                    .download(server, config, progress, sample_interval_ms)
                    .await
            }
        }
    }

    async fn upload(
        &self,
        server: &Server,
        config: &TransferConfig,
        progress: Arc<Tracker>,
        sample_interval_ms: u64,
    ) -> Result<BandwidthResult, Error> {
        match self.raw.check_availability(server).await {
            Ok(()) => {
                self.raw
                    .upload(server, config, progress, sample_interval_ms)
                    .await
            }
            Err(e) => {
                progress.warning(&http_fallback_warning(&e));
                self.http
                    .upload(server, config, progress, sample_interval_ms)
                    .await
            }
        }
    }

    fn transport_id(&self) -> &'static str {
        "auto"
    }

    async fn check_availability(&self, server: &Server) -> Result<(), Error> {
        match self.raw.check_availability(server).await {
            Ok(()) => Ok(()),
            Err(_) => self.http.check_availability(server).await,
        }
    }
}

/// Create the transport for a CLI protocol selection.
pub fn create_transport(
    kind: crate::cli::TransportType,
    client: reqwest::Client,
) -> Box<dyn TransferTransport> {
    match kind {
        crate::cli::TransportType::Http => Box::new(HttpTransport::new(client)),
        crate::cli::TransportType::Raw => Box::new(RawTcpTransport::new()),
        crate::cli::TransportType::Auto => Box::new(AutoTransport::new(client)),
    }
}

/// Transport identifier for a protocol selection before any phase runs.
#[must_use]
pub fn transport_id_for(kind: crate::cli::TransportType) -> &'static str {
    match kind {
        crate::cli::TransportType::Http => "http",
        crate::cli::TransportType::Raw => "raw_tcp",
        crate::cli::TransportType::Auto => "http",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn termination_policy_safety_timeout() {
        assert_eq!(
            TerminationPolicy::MaxBytes(100).safety_timeout(),
            Duration::from_secs(30)
        );
        assert_eq!(
            TerminationPolicy::Duration(Duration::from_secs(30)).safety_timeout(),
            Duration::from_secs(120)
        );
        assert_eq!(
            TerminationPolicy::Unlimited.safety_timeout(),
            Duration::from_secs(120)
        );
    }

    #[test]
    fn termination_policy_from_defaults() {
        let capped = TransferConfig::from_policy(4, TerminationPolicy::MaxBytes(1000));
        assert_eq!(capped.measurement_bytes, 1000);
        assert_eq!(capped.measurement_duration, Duration::from_secs(5));

        let timed =
            TransferConfig::from_policy(4, TerminationPolicy::Duration(Duration::from_secs(30)));
        assert_eq!(timed.measurement_bytes, u64::MAX);
        assert_eq!(timed.measurement_duration, Duration::from_secs(30));

        let bounded =
            TransferConfig::from_policy(4, TerminationPolicy::Duration(Duration::from_secs(180)));
        assert_eq!(bounded.measurement_duration, Duration::from_secs(120));

        let unlimited = TransferConfig::from_policy(1, TerminationPolicy::Unlimited);
        assert_eq!(unlimited.measurement_bytes, u64::MAX);
        assert_eq!(unlimited.measurement_duration, Duration::from_secs(120));
    }

    #[test]
    fn termination_reason_max_bytes_when_capped() {
        let policy = TerminationPolicy::MaxBytes(1000);
        assert_eq!(
            policy.termination_reason_for(1000, Duration::from_secs(1), 4),
            TerminationReason::MaxBytes
        );
        // Shortfall from dividing the cap across streams still counts as capped.
        assert_eq!(
            policy.termination_reason_for(999, Duration::from_secs(1), 4),
            TerminationReason::MaxBytes
        );
    }

    #[test]
    fn termination_reason_duration_when_deadline_elapses() {
        let policy = TerminationPolicy::Duration(Duration::from_secs(30));
        assert_eq!(
            policy.termination_reason_for(5_000_000, Duration::from_secs(30), 4),
            TerminationReason::Duration
        );
        let capped = TerminationPolicy::MaxBytes(1000);
        assert_eq!(
            capped.termination_reason_for(10, Duration::from_secs(5), 1),
            TerminationReason::Duration
        );
    }

    #[test]
    fn termination_reason_safety_timeout_for_unlimited() {
        assert_eq!(
            TerminationPolicy::Unlimited.termination_reason_for(10, Duration::from_secs(120), 1),
            TerminationReason::SafetyTimeout
        );
        let policy = TerminationPolicy::Duration(Duration::from_secs(30));
        assert_eq!(
            policy.termination_reason_for(10, Duration::from_secs(120), 1),
            TerminationReason::SafetyTimeout
        );
    }

    #[test]
    fn raw_endpoint_defaults_to_8080_and_keeps_explicit_port() {
        assert_eq!(
            raw_endpoint_from_url("http://speedtest.example.com/upload.php").unwrap(),
            ("speedtest.example.com".to_string(), 8080)
        );
        assert_eq!(
            raw_endpoint_from_url("http://speedtest.example.com:8080/upload.php").unwrap(),
            ("speedtest.example.com".to_string(), 8080)
        );
        assert_eq!(
            raw_endpoint_from_url("http://127.0.0.1:54321/upload.php").unwrap(),
            ("127.0.0.1".to_string(), 54321)
        );
    }

    #[test]
    fn upload_declared_total_counts_command_and_final_newline() {
        for payload in [0u64, 1, 100, 512 * 1024, 1_000_000] {
            let (total, command) = upload_declared_total(payload);
            assert_eq!(total, payload + command.len() as u64 + 1);
            assert!(command.starts_with("UPLOAD "));
            assert!(command.ends_with(" 0\n"));
        }
    }

    #[test]
    fn upload_chunk_starts_small_then_grows() {
        let budget = 64 * 1024 * 1024;
        assert_eq!(next_upload_chunk(0, budget), RAW_UPLOAD_FIRST_CHUNK);
        assert_eq!(
            next_upload_chunk(RAW_UPLOAD_FIRST_CHUNK, budget),
            RAW_UPLOAD_CHUNK
        );
        const { assert!(RAW_UPLOAD_FIRST_CHUNK < RAW_UPLOAD_CHUNK) };
    }

    #[test]
    fn upload_chunk_never_exceeds_remaining_budget() {
        assert_eq!(next_upload_chunk(0, 100), 100);
        assert_eq!(
            next_upload_chunk(RAW_UPLOAD_FIRST_CHUNK, RAW_UPLOAD_FIRST_CHUNK + 7),
            7
        );
        assert_eq!(next_upload_chunk(10, 10), 0);
        // A cap smaller than what was already sent must not underflow.
        assert_eq!(next_upload_chunk(20, 10), 0);
    }

    #[test]
    fn upload_chunks_cover_the_budget_exactly() {
        let budget = 20 * 1024 * 1024 + 123;
        let (mut sent, mut commands) = (0u64, 0u32);
        while sent < budget {
            let chunk = next_upload_chunk(sent, budget);
            assert!(chunk > 0);
            sent += chunk;
            commands += 1;
        }
        assert_eq!(sent, budget);
        // One small first command, then 4 MiB commands: far fewer round trips than
        // the 41 that fixed 512 KiB commands needed.
        assert!(commands < 12, "{commands} commands");
    }

    #[test]
    fn transport_type_default_is_http() {
        assert_eq!(
            crate::cli::TransportType::default(),
            crate::cli::TransportType::Http
        );
        assert_eq!(transport_id_for(crate::cli::TransportType::Raw), "raw_tcp");
    }

    #[tokio::test]
    async fn raw_transport_reports_clear_error_when_port_unreachable() {
        // Port 1 on loopback refuses immediately; raw mode must not fall back.
        let server = Server {
            id: "1".into(),
            url: "http://127.0.0.1:1/upload.php".into(),
            name: "local".into(),
            sponsor: "test".into(),
            country: "CA".into(),
            lat: 0.0,
            lon: 0.0,
            distance: 0.0,
        };
        let err = RawTcpTransport::new()
            .check_availability(&server)
            .await
            .unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("8080") || msg.contains("127.0.0.1:1"), "{msg}");
    }

    /// Minimal fake Speedtest.net raw TCP server for loopback tests.
    async fn fake_raw_server() -> (String, tokio::task::JoinHandle<()>) {
        fake_raw_server_with_hello_delay(Duration::ZERO).await
    }

    /// Fake raw server whose `HELLO` reply is delayed, to model slow connection setup.
    async fn fake_raw_server_with_hello_delay(
        hello_delay: Duration,
    ) -> (String, tokio::task::JoinHandle<()>) {
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        async fn read_line(stream: &mut tokio::net::TcpStream) -> Option<String> {
            let mut line = Vec::new();
            let mut byte = [0u8; 1];
            loop {
                match stream.read(&mut byte).await {
                    Ok(0) | Err(_) => return None,
                    Ok(_) => {
                        if byte[0] == b'\n' {
                            return Some(String::from_utf8_lossy(&line).to_string());
                        }
                        line.push(byte[0]);
                    }
                }
            }
        }

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = tokio::spawn(async move {
            let chunk = [0xABu8; 64 * 1024];
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                tokio::spawn(async move {
                    while let Some(line) = read_line(&mut socket).await {
                        let mut fields = line.split_whitespace();
                        match fields.next() {
                            Some("HI") => {
                                tokio::time::sleep(hello_delay).await;
                                let _ = socket.write_all(b"HELLO 2.11 (test)\n").await;
                            }
                            Some("PING") => {
                                let _ = socket.write_all(b"PONG 1700000000000\n").await;
                            }
                            Some("DOWNLOAD") => {
                                let n: u64 =
                                    fields.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                                let mut remaining = n;
                                while remaining > 0 {
                                    let take = (chunk.len() as u64).min(remaining) as usize;
                                    if socket.write_all(&chunk[..take]).await.is_err() {
                                        return;
                                    }
                                    remaining -= take as u64;
                                }
                            }
                            Some("UPLOAD") => {
                                let total: u64 =
                                    fields.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                                // Declared total counts the command line and
                                // its newline; the rest (payload + final
                                // newline) must be consumed before replying.
                                let to_read = total.saturating_sub(line.len() as u64 + 1);
                                let mut buf = vec![0u8; 64 * 1024];
                                let mut left = to_read;
                                while left > 0 {
                                    let want = (buf.len() as u64).min(left) as usize;
                                    match socket.read(&mut buf[..want]).await {
                                        Ok(0) | Err(_) => return,
                                        Ok(n) => left -= n as u64,
                                    }
                                }
                                let _ = socket
                                    .write_all(format!("OK {total} 1700000000000\n").as_bytes())
                                    .await;
                            }
                            Some("QUIT") => return,
                            _ => {
                                let _ = socket.write_all(b"ERROR\n").await;
                            }
                        }
                    }
                });
            }
        });
        (format!("http://127.0.0.1:{port}/upload.php"), handle)
    }

    fn test_server(url: String) -> Server {
        Server {
            id: "1".into(),
            url,
            name: "local".into(),
            sponsor: "test".into(),
            country: "CA".into(),
            lat: 0.0,
            lon: 0.0,
            distance: 0.0,
        }
    }

    #[tokio::test]
    #[ignore = "requires local socket binding"]
    async fn socket_regression_raw_transfers_reach_their_byte_limit_without_failures() {
        use crate::progress::Tracker;
        let (url, handle) = fake_raw_server().await;
        let server = test_server(url);
        let transport = RawTcpTransport::new();
        transport.check_availability(&server).await.unwrap();

        let mut config = TransferConfig::from_policy(1, TerminationPolicy::MaxBytes(200_000));
        config.warmup_bytes = 10_000;
        let progress = Arc::new(Tracker::new("download"));
        let result = transport
            .download(&server, &config, progress, 50)
            .await
            .unwrap();
        assert_eq!(result.transport, "raw_tcp");
        assert_eq!(result.total_bytes, 200_000);
        assert_eq!(result.failed_streams, 0);
        assert_eq!(result.termination_reason, TerminationReason::MaxBytes);
        assert!(result.avg_bps > 0.0);

        let progress = Arc::new(Tracker::new("upload"));
        let result = transport
            .upload(&server, &config, progress, 50)
            .await
            .unwrap();
        assert_eq!(result.transport, "raw_tcp");
        assert_eq!(result.total_bytes, 200_000);
        assert_eq!(result.failed_streams, 0);
        assert!(result.avg_bps > 0.0);
        handle.abort();
    }

    #[tokio::test]
    #[ignore = "requires local socket binding"]
    async fn raw_download_duration_policy_against_fake_server() {
        use crate::progress::Tracker;
        let (url, handle) = fake_raw_server().await;
        let server = test_server(url);
        let mut config =
            TransferConfig::from_policy(1, TerminationPolicy::Duration(Duration::from_millis(300)));
        config.warmup_bytes = 0;
        config.warmup_duration = Duration::ZERO;
        let progress = Arc::new(Tracker::new("download"));
        let start = std::time::Instant::now();
        let result = RawTcpTransport::new()
            .download(&server, &config, progress, 50)
            .await
            .unwrap();
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "{:?}",
            start.elapsed()
        );
        assert_eq!(result.termination_reason, TerminationReason::Duration);
        assert!(result.total_bytes > 0);
        handle.abort();
    }

    #[tokio::test]
    #[ignore = "requires local socket binding"]
    async fn raw_measurement_window_excludes_connection_setup() {
        use crate::progress::Tracker;
        let hello_delay = Duration::from_millis(400);
        let (url, handle) = fake_raw_server_with_hello_delay(hello_delay).await;
        let server = test_server(url);
        let mut config =
            TransferConfig::from_policy(1, TerminationPolicy::Duration(Duration::from_millis(200)));
        config.warmup_bytes = 0;
        config.warmup_duration = Duration::ZERO;
        let transport = RawTcpTransport::new();

        let result = transport
            .download(&server, &config, Arc::new(Tracker::new("download")), 50)
            .await
            .expect("a slow handshake must not consume the measurement window");
        assert!(result.total_bytes > 0);
        assert!(
            result.duration_secs < hello_delay.as_secs_f64(),
            "measured window {}s includes the {hello_delay:?} handshake",
            result.duration_secs
        );

        let result = transport
            .upload(&server, &config, Arc::new(Tracker::new("upload")), 50)
            .await
            .expect("a slow handshake must not consume the measurement window");
        assert!(result.total_bytes > 0);
        assert!(
            result.duration_secs < hello_delay.as_secs_f64(),
            "measured window {}s includes the {hello_delay:?} handshake",
            result.duration_secs
        );
        handle.abort();
    }

    /// Raw server that moves some data on each connection, then neither reads on nor drops the
    /// socket. It sends `last_words` first, or ends its side normally if there are none.
    async fn raw_server_that_gives_up(last_words: &'static str) -> String {
        use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/upload.php", listener.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((socket, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let mut socket = tokio::io::BufReader::new(socket);
                    let mut uploads = 0;
                    loop {
                        let mut line = String::new();
                        socket.read_line(&mut line).await?;
                        let mut fields = line.split_whitespace();
                        match (fields.next(), uploads) {
                            (Some("HI"), _) => socket.write_all(b"HELLO 2.11 (test)\n").await?,
                            (Some("UPLOAD"), 0) => {
                                let total: u64 = fields.next().unwrap().parse().unwrap();
                                let mut payload = (&mut socket).take(total - line.len() as u64);
                                tokio::io::copy(&mut payload, &mut tokio::io::sink()).await?;
                                socket.write_all(b"OK\n").await?;
                                uploads += 1;
                            }
                            (command, _) => {
                                if command == Some("DOWNLOAD") {
                                    socket.write_all(&[0; 1000]).await?;
                                }
                                if last_words.is_empty() {
                                    socket.shutdown().await?;
                                }
                                socket.write_all(last_words.as_bytes()).await?;
                                return std::future::pending::<std::io::Result<()>>().await;
                            }
                        }
                    }
                });
            }
        });
        url
    }

    #[tokio::test]
    #[ignore = "requires local socket binding"]
    async fn socket_regression_raw_transfers_fail_when_the_server_closes_early() {
        let server = test_server(raw_server_that_gives_up("").await);
        let mut config =
            TransferConfig::from_policy(2, TerminationPolicy::Duration(Duration::from_secs(5)));
        config.warmup_duration = Duration::ZERO;
        let transport = RawTcpTransport::new();
        let tracker = || Arc::new(Tracker::hidden("test"));

        let started = std::time::Instant::now();
        let (download, upload) = tokio::join!(
            transport.download(&server, &config, tracker(), 50),
            transport.upload(&server, &config, tracker(), 50),
        );
        assert_eq!(
            download.unwrap_err().to_string(),
            "Download test failed: raw TCP download: the server closed the connection early"
        );
        assert_eq!(
            upload.unwrap_err().to_string(),
            "Upload test failed: raw TCP transport: connection closed while reading response line"
        );
        assert!(started.elapsed() < Duration::from_secs(4), "noticed late");
    }

    #[tokio::test]
    #[ignore = "requires local socket binding"]
    async fn socket_regression_raw_upload_fails_when_the_server_refuses_it_midway() {
        let server = test_server(raw_server_that_gives_up("ERROR busy\n").await);
        let mut config =
            TransferConfig::from_policy(2, TerminationPolicy::Duration(Duration::from_secs(5)));
        config.warmup_duration = Duration::ZERO;

        let started = std::time::Instant::now();
        let upload = RawTcpTransport::new()
            .upload(&server, &config, Arc::new(Tracker::hidden("test")), 50)
            .await;
        assert_eq!(
            upload.unwrap_err().to_string(),
            "Upload test failed: raw TCP upload: unexpected acknowledgement 'ERROR busy' (expected OK)"
        );
        assert!(started.elapsed() < Duration::from_secs(4), "noticed late");
    }

    #[tokio::test]
    async fn raw_download_fails_promptly_when_peer_closes_after_partial_data() {
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        let (mut client, mut peer) = tokio::io::duplex(4096);
        tokio::spawn(async move {
            let mut byte = [0u8; 1];
            // Consume the DOWNLOAD command line, send a little data, then hang up.
            while peer.read(&mut byte).await.is_ok_and(|n| n == 1) && byte[0] != b'\n' {}
            let _ = peer.write_all(&[0xAB; 100]).await;
        });
        let state = LoopState::new(1_000_000, Arc::new(Tracker::hidden("Download")));
        let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
        let outcome = tokio::time::timeout(
            Duration::from_secs(2),
            measurement_download(&mut client, deadline, 1_000_000, &state, 50),
        )
        .await
        .expect("must not spin until the deadline");
        assert_eq!(
            outcome.unwrap_err().to_string(),
            "Download test failed: raw TCP download: the server closed the connection early"
        );
    }

    #[tokio::test]
    async fn raw_download_errors_when_peer_closes_before_any_data() {
        let (mut client, peer) = tokio::io::duplex(4096);
        drop(peer);
        let state = LoopState::new(1_000_000, Arc::new(Tracker::hidden("Download")));
        let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
        let outcome = tokio::time::timeout(
            Duration::from_secs(2),
            measurement_download(&mut client, deadline, 1_000_000, &state, 50),
        )
        .await
        .expect("must not spin until the deadline");
        assert!(matches!(outcome, Err(Error::DownloadFailure(_))));
    }
}
