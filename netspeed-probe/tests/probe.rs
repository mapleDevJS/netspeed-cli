// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Loopback socket tests for the Probe limits and endpoints.

use netspeed_probe::{IDENTITY_PATH, Limits, Probe};
use std::net::SocketAddr;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

async fn start(limits: Limits) -> SocketAddr {
    let probe = Probe::bind("127.0.0.1:0".parse().unwrap(), limits)
        .await
        .unwrap();
    let addr = probe.local_addr().unwrap();
    tokio::spawn(probe.serve(std::future::pending()));
    addr
}

/// Send one request with `Connection: close` and return (status, body length).
async fn request(addr: SocketAddr, head: &str, body: &[u8]) -> (u16, usize) {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream
        .write_all(format!("{head}\r\nHost: probe\r\nConnection: close\r\n\r\n").as_bytes())
        .await
        .unwrap();
    // A rejected upload may close before the body is written; that is the point.
    let _ = stream.write_all(body).await;
    let mut response = Vec::new();
    let _ = stream.read_to_end(&mut response).await;
    let split = response
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("response head");
    let status = std::str::from_utf8(&response[..split])
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    (status, response.len() - split - 4)
}

#[tokio::test]
#[ignore = "binds a loopback socket"]
async fn identity_latency_download_and_upload_work() {
    let addr = start(Limits::default()).await;
    let (status, len) = request(addr, &format!("GET {IDENTITY_PATH} HTTP/1.1"), b"").await;
    assert_eq!((status, len > 20), (200, true));
    assert_eq!(
        request(addr, "GET /latency.txt HTTP/1.1", b"").await,
        (200, 10)
    );
    assert_eq!(
        request(addr, "GET /random2000x2000.jpg HTTP/1.1", b"").await,
        (200, 8_000_000)
    );
    let payload = vec![7u8; 1000];
    let head = "POST /upload.php HTTP/1.1\r\nContent-Length: 1000";
    assert_eq!(
        request(addr, head, &payload).await,
        (200, "size=1000\n".len())
    );
    assert_eq!(request(addr, "GET /nope HTTP/1.1", b"").await.0, 404);
}

#[tokio::test]
#[ignore = "binds a loopback socket"]
async fn per_request_limit_is_rejected_without_a_body() {
    let addr = start(Limits {
        max_request_bytes: 1_000_000,
        ..Limits::default()
    })
    .await;
    let (status, _) = request(addr, "GET /random2000x2000.jpg HTTP/1.1", b"").await;
    assert_eq!(status, 413);
    let head = "POST /upload.php HTTP/1.1\r\nContent-Length: 2000000";
    assert_eq!(request(addr, head, b"").await.0, 413);
}

#[tokio::test]
#[ignore = "binds a loopback socket"]
async fn total_traffic_cap_rejects_the_request_that_would_exceed_it() {
    let addr = start(Limits {
        max_total_bytes: 9_000_000,
        ..Limits::default()
    })
    .await;
    assert_eq!(
        request(addr, "GET /random2000x2000.jpg HTTP/1.1", b"").await,
        (200, 8_000_000)
    );
    assert_eq!(
        request(addr, "GET /random2000x2000.jpg HTTP/1.1", b"")
            .await
            .0,
        429
    );
    // Latency probes do not consume the traffic budget.
    assert_eq!(request(addr, "GET /latency.txt HTTP/1.1", b"").await.0, 200);
}

#[tokio::test]
#[ignore = "binds a loopback socket"]
async fn connection_cap_answers_busy() {
    let addr = start(Limits {
        max_connections: 1,
        ..Limits::default()
    })
    .await;
    let _held = TcpStream::connect(addr).await.unwrap();
    // Give the accept loop time to register the held connection.
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(request(addr, "GET /latency.txt HTTP/1.1", b"").await.0, 503);
}

#[tokio::test]
#[ignore = "binds a loopback socket"]
async fn request_timeout_terminates_a_stalled_upload() {
    let addr = start(Limits {
        request_timeout: Duration::from_secs(1),
        ..Limits::default()
    })
    .await;
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream
        .write_all(b"POST /upload.php HTTP/1.1\r\nContent-Length: 1000\r\n\r\npartial")
        .await
        .unwrap();
    let mut rest = Vec::new();
    let closed = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut rest)).await;
    assert!(closed.is_ok(), "probe must close the stalled connection");
    assert!(
        rest.is_empty(),
        "no success response for a truncated upload"
    );
}

/// Open a connection from a specific loopback source address. `None` when the
/// platform does not route that address (macOS only has 127.0.0.1 by default).
async fn connect_from(source: &str, addr: SocketAddr) -> Option<TcpStream> {
    let socket = tokio::net::TcpSocket::new_v4().ok()?;
    socket.bind(format!("{source}:0").parse().unwrap()).ok()?;
    socket.connect(addr).await.ok()
}

async fn status_on(stream: &mut TcpStream) -> u16 {
    stream
        .write_all(b"GET /latency.txt HTTP/1.1\r\nHost: probe\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut response = Vec::new();
    let _ = stream.read_to_end(&mut response).await;
    std::str::from_utf8(&response)
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap()
}

#[tokio::test]
#[ignore = "binds a loopback socket"]
async fn per_client_connection_cap_fails_closed_with_429_and_spares_other_sources() {
    let addr = start(Limits {
        max_connections_per_client: Some(1),
        ..Limits::default()
    })
    .await;
    let _held = TcpStream::connect(addr).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    // Same source: refused with 429, not the global 503.
    assert_eq!(request(addr, "GET /latency.txt HTTP/1.1", b"").await.0, 429);
    match connect_from("127.0.0.2", addr).await {
        Some(mut other) => assert_eq!(status_on(&mut other).await, 200),
        None => eprintln!("127.0.0.2 not routable here; cross-source check skipped"),
    }
}

#[tokio::test]
#[ignore = "binds a loopback socket"]
async fn per_client_byte_share_leaves_budget_for_other_sources() {
    let addr = start(Limits {
        max_total_bytes: 20_000_000,
        max_bytes_per_client: Some(9_000_000),
        ..Limits::default()
    })
    .await;
    let get = "GET /random2000x2000.jpg HTTP/1.1";
    assert_eq!(request(addr, get, b"").await, (200, 8_000_000));
    assert_eq!(request(addr, get, b"").await.0, 429);
    // The refused request did not spend global budget.
    if let Some(mut other) = connect_from("127.0.0.2", addr).await {
        other
            .write_all(format!("{get}\r\nHost: probe\r\nConnection: close\r\n\r\n").as_bytes())
            .await
            .unwrap();
        let mut response = Vec::new();
        other.read_to_end(&mut response).await.unwrap();
        assert!(response.starts_with(b"HTTP/1.1 200"));
    } else {
        eprintln!("127.0.0.2 not routable here; cross-source check skipped");
    }
}

#[tokio::test]
#[ignore = "binds a loopback socket"]
async fn request_rate_limit_answers_429_then_recovers() {
    let addr = start(Limits {
        max_requests_per_second: Some(3),
        ..Limits::default()
    })
    .await;
    let mut statuses = Vec::new();
    for _ in 0..5 {
        statuses.push(request(addr, "GET /latency.txt HTTP/1.1", b"").await.0);
    }
    assert_eq!(&statuses[..3], &[200, 200, 200]);
    assert!(statuses[3..].iter().all(|s| *s == 429), "{statuses:?}");
    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert_eq!(request(addr, "GET /latency.txt HTTP/1.1", b"").await.0, 200);
}

#[tokio::test]
#[ignore = "binds a loopback socket"]
async fn per_client_limits_are_off_by_default() {
    let addr = start(Limits::default()).await;
    for _ in 0..50 {
        assert_eq!(request(addr, "GET /latency.txt HTTP/1.1", b"").await.0, 200);
    }
}
