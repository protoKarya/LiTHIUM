//! HTTP/1.0 client. Loopback and authorized LAN seats only.
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

pub struct Reply {
    pub status: u16,
    pub body: String,
}

pub fn get(host: &str, port: u16, path: &str, timeout: Duration) -> Result<Reply, String> {
    exchange(host, port, &format!("GET {path} HTTP/1.0\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n"), timeout, 512_000)
}

pub struct StreamEnd {
    pub status: u16,
    pub timed_out: bool,
}

pub fn post_lines(
    host: &str,
    port: u16,
    path: &str,
    body: &str,
    timeout: Duration,
    mut on_line: impl FnMut(&str),
) -> Result<StreamEnd, String> {
    let req = format!(
        "POST {path} HTTP/1.0\r\nHost: {host}:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let addr = format!("{host}:{port}");
    let mut stream = TcpStream::connect_timeout(
        &addr.parse().map_err(|e| format!("bad addr {addr}: {e}"))?,
        Duration::from_secs(3),
    )
    .map_err(|e| format!("connect {addr}: {e}"))?;
    stream.set_write_timeout(Some(Duration::from_secs(5))).ok();
    stream.write_all(req.as_bytes()).map_err(|e| format!("write {addr}: {e}"))?;
    let deadline = Instant::now() + timeout;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let mut header_done = false;
    let mut status = 0u16;
    let mut pending = String::new();
    let mut timed_out = false;
    loop {
        if Instant::now() >= deadline {
            timed_out = true;
            break;
        }
        let left = deadline.saturating_duration_since(Instant::now()).max(Duration::from_millis(1));
        stream.set_read_timeout(Some(left)).ok();
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if !header_done {
                    if let Some(pos) = find_header_end(&buf) {
                        let head = String::from_utf8_lossy(&buf[..pos.end]).to_string();
                        status = head.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
                        pending.push_str(&String::from_utf8_lossy(&buf[pos.body..]));
                        header_done = true;
                        buf.clear();
                        drain_lines(&mut pending, &mut on_line);
                    }
                } else {
                    pending.push_str(&String::from_utf8_lossy(&chunk[..n]));
                    drain_lines(&mut pending, &mut on_line);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => {
                timed_out = true;
                break;
            }
            Err(e) => {
                if !header_done && buf.is_empty() {
                    return Err(format!("read {addr}: {e}"));
                }
                break;
            }
        }
    }
    if !pending.trim().is_empty() {
        on_line(pending.trim());
    }
    Ok(StreamEnd { status, timed_out })
}

struct Split {
    end: usize,
    body: usize,
}

fn find_header_end(buf: &[u8]) -> Option<Split> {
    if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
        return Some(Split { end: i, body: i + 4 });
    }
    if let Some(i) = buf.windows(2).position(|w| w == b"\n\n") {
        return Some(Split { end: i, body: i + 2 });
    }
    None
}

fn drain_lines(pending: &mut String, on_line: &mut impl FnMut(&str)) {
    while let Some(i) = pending.find('\n') {
        let line = pending[..i].trim().to_string();
        pending.replace_range(..i + 1, "");
        if !line.is_empty() {
            on_line(&line);
        }
    }
}

pub fn post(host: &str, port: u16, path: &str, body: &str, timeout: Duration) -> Result<Reply, String> {
    let req = format!(
        "POST {path} HTTP/1.0\r\nHost: {host}:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    exchange(host, port, &req, timeout, 4_000_000)
}

fn exchange(host: &str, port: u16, req: &str, timeout: Duration, cap: usize) -> Result<Reply, String> {
    let addr = format!("{host}:{port}");
    let mut stream = TcpStream::connect_timeout(
        &addr.parse().map_err(|e| format!("bad addr {addr}: {e}"))?,
        timeout.min(Duration::from_secs(3)),
    )
    .map_err(|e| format!("connect {addr}: {e}"))?;
    stream.set_read_timeout(Some(timeout)).ok();
    stream.set_write_timeout(Some(Duration::from_secs(5))).ok();
    stream.write_all(req.as_bytes()).map_err(|e| format!("write {addr}: {e}"))?;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    while buf.len() < cap {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => break,
            Err(e) => {
                if buf.is_empty() {
                    return Err(format!("read {addr}: {e}"));
                }
                break;
            }
        }
    }
    let raw = String::from_utf8_lossy(&buf);
    let (head, body) = split_head(&raw);
    let status = head.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    Ok(Reply { status, body: body.to_string() })
}

fn split_head(raw: &str) -> (&str, &str) {
    if let Some(i) = raw.find("\r\n\r\n") {
        return (&raw[..i], &raw[i + 4..]);
    }
    if let Some(i) = raw.find("\n\n") {
        return (&raw[..i], &raw[i + 2..]);
    }
    (raw, "")
}

pub fn probe(host: &str, port: u16, path: &str, timeout_ms: u64) -> bool {
    match get(host, port, path, Duration::from_millis(timeout_ms)) {
        Ok(r) => r.status == 200 || r.status == 204,
        Err(_) => false,
    }
}
