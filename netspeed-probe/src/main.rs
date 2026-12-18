// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! `netspeed-probe` command line. See `netspeed-probe/README.md`.

use netspeed_probe::{Limits, Probe, VERSION, check_bind_policy};
use std::io::Write;
use std::net::SocketAddr;
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str = "\
netspeed-probe: bounded HTTP measurement endpoint for netspeed-cli --probe-url

USAGE:
    netspeed-probe [OPTIONS]

OPTIONS:
    --listen <ADDR:PORT>         Address to listen on [default: 127.0.0.1:8787]
    --allow-non-loopback         Allow a non-loopback --listen address (trusted private networks only)
    --max-connections <N>        Simultaneous connections [default: 8]
    --max-request-bytes <SIZE>   Payload bytes per request [default: 32MiB]
    --max-total-bytes <SIZE>     Payload bytes for the process lifetime [default: 2GiB]
    --request-timeout <SECONDS>  Wall-clock limit per request [default: 60]
    --max-connections-per-client <N>  Connections per source IP [default: off]
    --max-bytes-per-client <SIZE>     Share of --max-total-bytes per source IP [default: off]
    --max-requests-per-second <N>     Requests per second per source IP [default: off]
    -h, --help                   Print help
    -V, --version                Print version

A per-source limit that is exceeded answers 429. All three are off by default.

SIZE is a byte count with an optional KiB, MiB or GiB suffix (for example 64MiB).
Stop with Ctrl-C or SIGTERM.";

struct Options {
    listen: SocketAddr,
    allow_non_loopback: bool,
    limits: Limits,
}

fn parse_size(value: &str) -> Result<u64, String> {
    let value = value.trim();
    let (digits, multiplier) = [("GiB", 1u64 << 30), ("MiB", 1 << 20), ("KiB", 1 << 10)]
        .into_iter()
        .find_map(|(suffix, multiplier)| value.strip_suffix(suffix).map(|d| (d, multiplier)))
        .unwrap_or((value, 1));
    digits
        .trim()
        .parse::<u64>()
        .ok()
        .and_then(|n| n.checked_mul(multiplier))
        .filter(|n| *n > 0)
        .ok_or_else(|| format!("invalid size '{value}'"))
}

fn parse_args(args: impl Iterator<Item = String>) -> Result<Option<Options>, String> {
    let mut options = Options {
        listen: "127.0.0.1:8787".parse().map_err(|e| format!("{e}"))?,
        allow_non_loopback: false,
        limits: Limits::default(),
    };
    let mut args = args;
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value"));
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("netspeed-probe {VERSION}");
                return Ok(None);
            }
            "--allow-non-loopback" => options.allow_non_loopback = true,
            "--listen" => {
                options.listen = value("--listen")?
                    .parse()
                    .map_err(|e| format!("invalid --listen address: {e}"))?;
            }
            "--max-connections" => {
                options.limits.max_connections = value("--max-connections")?
                    .parse::<usize>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or("invalid --max-connections")?;
            }
            "--max-request-bytes" => {
                options.limits.max_request_bytes = parse_size(&value("--max-request-bytes")?)?;
            }
            "--max-total-bytes" => {
                options.limits.max_total_bytes = parse_size(&value("--max-total-bytes")?)?;
            }
            "--request-timeout" => {
                let seconds = value("--request-timeout")?
                    .parse::<u64>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or("invalid --request-timeout")?;
                options.limits.request_timeout = Duration::from_secs(seconds);
            }
            "--max-connections-per-client" => {
                options.limits.max_connections_per_client = Some(
                    value("--max-connections-per-client")?
                        .parse::<usize>()
                        .ok()
                        .filter(|n| *n > 0)
                        .ok_or("invalid --max-connections-per-client")?,
                );
            }
            "--max-bytes-per-client" => {
                options.limits.max_bytes_per_client =
                    Some(parse_size(&value("--max-bytes-per-client")?)?);
            }
            "--max-requests-per-second" => {
                options.limits.max_requests_per_second = Some(
                    value("--max-requests-per-second")?
                        .parse::<u32>()
                        .ok()
                        .filter(|n| *n > 0)
                        .ok_or("invalid --max-requests-per-second")?,
                );
            }
            other => return Err(format!("unknown option '{other}'")),
        }
    }
    Ok(Some(options))
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut terminate = signal(SignalKind::terminate()).ok();
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            () = async {
                match terminate.as_mut() {
                    Some(stream) => { stream.recv().await; }
                    None => std::future::pending::<()>().await,
                }
            } => {}
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let options = match parse_args(std::env::args().skip(1)) {
        Ok(Some(options)) => options,
        Ok(None) => return ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("netspeed-probe: {message}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if let Err(message) = check_bind_policy(options.listen, options.allow_non_loopback) {
        eprintln!("netspeed-probe: {message}");
        return ExitCode::from(2);
    }
    let probe = match Probe::bind(options.listen, options.limits).await {
        Ok(probe) => probe,
        Err(error) => {
            eprintln!(
                "netspeed-probe: cannot listen on {}: {error}",
                options.listen
            );
            return ExitCode::from(1);
        }
    };
    let address = probe.local_addr().unwrap_or(options.listen);
    let limits = options.limits;
    println!(
        "netspeed-probe {VERSION} listening on {address} (max_connections={} max_request_bytes={} max_total_bytes={} request_timeout_secs={})",
        limits.max_connections,
        limits.max_request_bytes,
        limits.max_total_bytes,
        limits.request_timeout.as_secs()
    );
    if limits.max_connections_per_client.is_some()
        || limits.max_bytes_per_client.is_some()
        || limits.max_requests_per_second.is_some()
    {
        println!(
            "per-client limits: max_connections_per_client={:?} max_bytes_per_client={:?} max_requests_per_second={:?}",
            limits.max_connections_per_client,
            limits.max_bytes_per_client,
            limits.max_requests_per_second
        );
    }
    let _ = std::io::stdout().flush();
    match probe.serve(shutdown_signal()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("netspeed-probe: {error}");
            ExitCode::from(1)
        }
    }
}
