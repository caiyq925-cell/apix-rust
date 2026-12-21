//! Local controllable HTTP/1.1 test service for APIX M0-002 integration tests and desktop smoke.
//! Binds loopback only in the binary entry point; tests bind `127.0.0.1:0` for an ephemeral port.

use std::io;
use std::net::SocketAddr;
use std::time::Duration;

use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

const MAX_REQUEST_HEAD: usize = 64 * 1024;
const MAX_REQUEST_BODY: usize = 16 * 1024 * 1024;

pub async fn bind(addr: &str) -> io::Result<(SocketAddr, JoinHandle<()>)> {
    let listener = TcpListener::bind(addr).await?;
    let local_addr = listener.local_addr()?;
    let handle = tokio::spawn(async move {
        let _ = serve(listener).await;
    });
    Ok((local_addr, handle))
}

pub async fn serve(listener: TcpListener) -> io::Result<()> {
    loop {
        let (stream, _) = listener.accept().await?;
        tokio::spawn(async move {
            let _ = handle_connection(stream).await;
        });
    }
}

struct ParsedRequest {
    method: String,
    path: String,
    query: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl ParsedRequest {
    fn query_param(&self, name: &str) -> Option<&str> {
        self.query.split('&').find_map(|pair| {
            let (key, value) = pair.split_once('=')?;
            (key == name).then_some(value)
        })
    }

    fn query_u64(&self, name: &str, default: u64) -> u64 {
        self.query_param(name)
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(default)
    }
}

async fn handle_connection(mut stream: TcpStream) -> io::Result<()> {
    let Some(request) = read_request(&mut stream).await? else {
        return Ok(());
    };
    let route = request.path.as_str();
    if route == "/ok" {
        return write_simple(
            &mut stream,
            "200 OK",
            "application/json",
            br#"{"ok":true,"service":"apix-test-server"}"#,
        )
        .await;
    }
    if route == "/echo" {
        return write_echo(&mut stream, &request).await;
    }
    if route == "/slow" {
        let delay = request.query_u64("ms", 1000).min(60_000);
        tokio::time::sleep(Duration::from_millis(delay)).await;
        let body = format!("{{\"delayedMs\":{delay}}}");
        return write_simple(&mut stream, "200 OK", "application/json", body.as_bytes()).await;
    }
    if route == "/chunked" {
        return write_chunked(&mut stream, &request).await;
    }
    if route == "/no-length" {
        return write_no_length(&mut stream, &request).await;
    }
    if route == "/large" {
        return write_large(&mut stream, &request).await;
    }
    if route == "/binary" {
        return write_binary(&mut stream, &request).await;
    }
    if route == "/hang-headers" {
        wait_for_disconnect(&mut stream).await;
        return Ok(());
    }
    if route == "/stall-body" {
        return write_stall_body(&mut stream).await;
    }
    if route == "/reset" {
        return Ok(());
    }
    if let Some(code_text) = route.strip_prefix("/status/") {
        return write_status(&mut stream, code_text).await;
    }
    write_simple(&mut stream, "404 Not Found", "text/plain", b"not found").await
}

async fn read_request(stream: &mut TcpStream) -> io::Result<Option<ParsedRequest>> {
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 4096];
    let head_end = loop {
        if let Some(position) = find_head_end(&buffer) {
            break position;
        }
        if buffer.len() > MAX_REQUEST_HEAD {
            return Ok(None);
        }
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            return Ok(None);
        }
        buffer.extend_from_slice(&chunk[..read]);
    };
    let head = String::from_utf8_lossy(&buffer[..head_end]).into_owned();
    let request_line = head.lines().next().unwrap_or_default();
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let target = parts.next().unwrap_or_default();
    if method.is_empty() || target.is_empty() {
        return Ok(None);
    }
    let (path, query) = target
        .split_once('?')
        .map_or((target, ""), |(path, query)| (path, query));
    let mut headers = Vec::new();
    for line in head.lines().skip(1) {
        if let Some((key, value)) = line.split_once(':') {
            headers.push((key.trim().to_owned(), value.trim().to_owned()));
        }
    }
    let content_length = headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.parse::<usize>().ok())
        .unwrap_or(0)
        .min(MAX_REQUEST_BODY);
    let body_start = head_end + 4;
    let mut body = buffer[body_start..].to_vec();
    while body.len() < content_length {
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read]);
        if body.len() > MAX_REQUEST_BODY {
            body.truncate(MAX_REQUEST_BODY);
            break;
        }
    }
    body.truncate(content_length);
    Ok(Some(ParsedRequest {
        method,
        path: path.to_owned(),
        query: query.to_owned(),
        headers,
        body,
    }))
}

fn find_head_end(buffer: &[u8]) -> Option<usize> {
    buffer.windows(4).position(|window| window == b"\r\n\r\n")
}

async fn write_echo(stream: &mut TcpStream, request: &ParsedRequest) -> io::Result<()> {
    let headers: Vec<Vec<String>> = request
        .headers
        .iter()
        .map(|(key, value)| vec![key.clone(), value.clone()])
        .collect();
    let body = json!({
        "method": request.method,
        "path": request.path,
        "headers": headers,
        "body": String::from_utf8_lossy(&request.body),
        "bodyLength": request.body.len(),
    });
    write_simple(
        stream,
        "200 OK",
        "application/json",
        body.to_string().as_bytes(),
    )
    .await
}

async fn write_status(stream: &mut TcpStream, code_text: &str) -> io::Result<()> {
    let Ok(code) = code_text.parse::<u16>() else {
        return write_simple(stream, "400 Bad Request", "text/plain", b"invalid status").await;
    };
    if !(100..=599).contains(&code) {
        return write_simple(stream, "400 Bad Request", "text/plain", b"invalid status").await;
    }
    let reason = reason_phrase(code);
    let status_line = format!("{code} {reason}");
    let body = format!("status {code}");
    write_simple(stream, &status_line, "text/plain", body.as_bytes()).await
}

async fn write_chunked(stream: &mut TcpStream, request: &ParsedRequest) -> io::Result<()> {
    let count = request.query_u64("count", 4).clamp(1, 10_000);
    let delay_ms = request.query_u64("delayMs", 20).min(1_000);
    let size = request.query_u64("size", 0);
    let headers = "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nTransfer-Encoding: chunked\r\nConnection: close\r\nX-Test-Mode: chunked\r\n\r\n";
    stream.write_all(headers.as_bytes()).await?;
    for index in 0..count {
        let payload = if size > 0 {
            let size = size.min(65_536) as usize;
            let fill = b'a' + ((index % 26) as u8);
            vec![fill; size]
        } else {
            format!("chunk-{index}\n").into_bytes()
        };
        let header = format!("{:X}\r\n", payload.len());
        stream.write_all(header.as_bytes()).await?;
        stream.write_all(&payload).await?;
        stream.write_all(b"\r\n").await?;
        stream.flush().await?;
        if delay_ms > 0 {
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        }
    }
    stream.write_all(b"0\r\n\r\n").await?;
    stream.flush().await?;
    stream.shutdown().await
}

async fn write_no_length(stream: &mut TcpStream, request: &ParsedRequest) -> io::Result<()> {
    let bytes = request.query_u64("bytes", 0) as usize;
    let body: Vec<u8> = if bytes == 0 {
        b"close-delimited-body".to_vec()
    } else {
        (0..bytes)
            .map(|index| b'a' + ((index % 26) as u8))
            .collect()
    };
    let headers = "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\n";
    stream.write_all(headers.as_bytes()).await?;
    stream.write_all(&body).await?;
    stream.flush().await?;
    stream.shutdown().await
}

async fn write_large(stream: &mut TcpStream, request: &ParsedRequest) -> io::Result<()> {
    let total = request.query_u64("bytes", 1_048_576).min(64 * 1024 * 1024) as usize;
    let headers = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {total}\r\nConnection: close\r\nX-Test-Mode: large\r\n\r\n"
    );
    stream.write_all(headers.as_bytes()).await?;
    let mut offset = 0;
    while offset < total {
        let take = (total - offset).min(16 * 1024);
        let chunk: Vec<u8> = (0..take)
            .map(|index| b'a' + (((offset + index) % 26) as u8))
            .collect();
        stream.write_all(&chunk).await?;
        offset += take;
    }
    stream.flush().await?;
    stream.shutdown().await
}

async fn write_binary(stream: &mut TcpStream, request: &ParsedRequest) -> io::Result<()> {
    let total = request.query_u64("bytes", 512).min(16 * 1024 * 1024) as usize;
    let pattern: [u8; 9] = [0xff, 0xfe, 0x00, 0x80, 0xc3, 0x28, b'B', b'i', b'n'];
    let body: Vec<u8> = (0..total)
        .map(|index| pattern[index % pattern.len()])
        .collect();
    let headers = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\nX-Test-Mode: binary\r\n\r\n",
        body.len()
    );
    stream.write_all(headers.as_bytes()).await?;
    stream.write_all(&body).await?;
    stream.flush().await?;
    stream.shutdown().await
}

async fn write_stall_body(stream: &mut TcpStream) -> io::Result<()> {
    let headers = "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nTransfer-Encoding: chunked\r\nConnection: close\r\nX-Test-Mode: stall-body\r\n\r\n";
    stream.write_all(headers.as_bytes()).await?;
    let payload = b"partial-chunk\n";
    stream
        .write_all(format!("{:X}\r\n", payload.len()).as_bytes())
        .await?;
    stream.write_all(payload).await?;
    stream.write_all(b"\r\n").await?;
    stream.flush().await?;
    wait_for_disconnect(stream).await;
    Ok(())
}

async fn wait_for_disconnect(stream: &mut TcpStream) {
    let mut buffer = [0_u8; 1];
    tokio::select! {
        _ = tokio::time::sleep(Duration::from_secs(60)) => {}
        _ = stream.read(&mut buffer) => {}
    }
}

async fn write_simple(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> io::Result<()> {
    let headers = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(headers.as_bytes()).await?;
    stream.write_all(body).await?;
    stream.flush().await?;
    stream.shutdown().await
}

fn reason_phrase(code: u16) -> &'static str {
    match code {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        418 => "I'm a teapot",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "Status",
    }
}
