//! Local controllable HTTP/1.1 test service for APIX integration tests and desktop smoke.
//! Plain mode binds loopback only in the binary entry point; tests bind `127.0.0.1:0` for an
//! ephemeral port. TLS mode (`bind_tls` / `--tls`) uses fixed TEST-ONLY certificates from
//! `testdata/` (SAN `localhost` + `127.0.0.1`) and refuses non-loopback bind addresses.

use std::collections::HashMap;
use std::io;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use serde_json::json;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio_rustls::TlsAcceptor;

#[path = "network_routes.rs"]
mod network_routes;
#[path = "oauth_routes.rs"]
mod oauth_routes;
pub use oauth_routes::{
    TEST_JWT_SIGNING_KEY, TEST_OAUTH_CLIENT_ID, TEST_OAUTH_CLIENT_SECRET,
    TEST_OAUTH_PUBLIC_CLIENT_ID,
};

const MAX_REQUEST_HEAD: usize = 64 * 1024;
const MAX_REQUEST_BODY: usize = 16 * 1024 * 1024;

/// TEST-ONLY root CA that signed the loopback server leaf (DER).
pub const TEST_CA_CERT_DER: &[u8] = include_bytes!("../testdata/test-only-ca.der");
/// TEST-ONLY root CA PEM for session-memory CA tests.
pub const TEST_CA_CERT_PEM: &str = include_str!("../testdata/test-only-ca.pem");
/// TEST-ONLY server leaf certificate (DER, SAN `localhost`, `127.0.0.1`).
pub const TEST_SERVER_CERT_DER: &[u8] = include_bytes!("../testdata/test-only-server.der");
/// TEST-ONLY server leaf private key (PKCS#8 DER). Not a real credential.
pub const TEST_SERVER_KEY_PKCS8_DER: &[u8] = include_bytes!("../testdata/test-only-server-key.pk8");
/// TEST-ONLY mTLS root CA and client identity fixtures (same synthetic test family).
pub const TEST_MTLS_CA_DER: &[u8] = include_bytes!("../testdata/test-only-mtls-ca.der");
pub const TEST_MTLS_SERVER_DER: &[u8] = include_bytes!("../testdata/test-only-mtls-server.der");
pub const TEST_MTLS_SERVER_KEY_PKCS8_DER: &[u8] =
    include_bytes!("../testdata/test-only-mtls-server-key.pk8");
pub const TEST_MTLS_CA_PEM: &str = include_str!("../testdata/test-only-mtls-ca.pem");
pub const TEST_MTLS_CLIENT_IDENTITY_PEM: &str =
    include_str!("../testdata/test-only-mtls-client-identity.pem");

#[allow(deprecated)] // ring-only test server; post-quantum algorithms are irrelevant here.
pub fn test_tls_acceptor() -> io::Result<TlsAcceptor> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let certs = vec![CertificateDer::from(TEST_SERVER_CERT_DER.to_vec())];
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(TEST_SERVER_KEY_PKCS8_DER.to_vec()));
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| io::Error::other("failed to configure TLS protocol versions"))?
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map_err(|_| io::Error::other("failed to configure TLS server certificate"))?;
    Ok(TlsAcceptor::from(Arc::new(config)))
}

pub async fn bind(addr: &str) -> io::Result<(SocketAddr, JoinHandle<()>)> {
    let listener = TcpListener::bind(addr).await?;
    let local_addr = listener.local_addr()?;
    let handle = tokio::spawn(async move {
        let _ = serve(listener).await;
    });
    Ok((local_addr, handle))
}

/// Starts the HTTPS test service using the fixed TEST-ONLY certificate chain.
/// Only loopback bind addresses are accepted so the test service is never exposed off-host.
pub async fn bind_tls(addr: &str) -> io::Result<(SocketAddr, JoinHandle<()>)> {
    let requested: SocketAddr = addr.parse().map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "TLS test server requires a literal loopback socket address",
        )
    })?;
    if !requested.ip().is_loopback() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "TLS test server only binds loopback addresses",
        ));
    }
    let acceptor = test_tls_acceptor()?;
    let listener = TcpListener::bind(requested).await?;
    let local_addr = listener.local_addr()?;
    let handle = tokio::spawn(async move {
        let _ = serve_tls(listener, acceptor).await;
    });
    Ok((local_addr, handle))
}

#[allow(deprecated)]
pub async fn bind_tls_mtls(addr: &str) -> io::Result<(SocketAddr, JoinHandle<()>)> {
    let requested: SocketAddr = addr.parse().map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "TLS test server requires a literal loopback socket address",
        )
    })?;
    if !requested.ip().is_loopback() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "TLS test server only binds loopback addresses",
        ));
    }
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut roots = rustls::RootCertStore::empty();
    roots
        .add(CertificateDer::from(TEST_MTLS_CA_DER.to_vec()))
        .map_err(|_| io::Error::other("failed to load mTLS test root"))?;
    let verifier =
        rustls::server::WebPkiClientVerifier::builder_with_provider(roots.into(), provider.clone())
            .build()
            .map_err(|_| io::Error::other("failed to configure client verifier"))?;
    let certs = vec![CertificateDer::from(TEST_MTLS_SERVER_DER.to_vec())];
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(
        TEST_MTLS_SERVER_KEY_PKCS8_DER.to_vec(),
    ));
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| io::Error::other("failed to configure TLS protocol versions"))?
        .with_client_cert_verifier(verifier)
        .with_single_cert(certs, key)
        .map_err(|_| io::Error::other("failed to configure mTLS server certificate"))?;
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let listener = TcpListener::bind(requested).await?;
    let local_addr = listener.local_addr()?;
    let handle = tokio::spawn(async move {
        let _ = serve_tls(listener, acceptor).await;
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

pub async fn serve_tls(listener: TcpListener, acceptor: TlsAcceptor) -> io::Result<()> {
    loop {
        let (stream, _) = listener.accept().await?;
        let acceptor = acceptor.clone();
        tokio::spawn(async move {
            // Clients that reject the test certificate fail the handshake here; that is expected.
            if let Ok(tls_stream) = acceptor.accept(stream).await {
                let _ = handle_connection(tls_stream).await;
            }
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

async fn handle_connection<S>(mut stream: S) -> io::Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let Some(request) = read_request(&mut stream).await? else {
        return Ok(());
    };
    println!("[apix-test-server] {} {}", request.method, request.path);
    if let Some(result) = oauth_routes::handle(&mut stream, &request).await {
        return result;
    }
    if let Some(result) = network_routes::handle(&mut stream, &request).await {
        return result;
    }
    let route = request.path.as_str();
    if route == "/form-echo" {
        return write_form_echo(&mut stream, &request).await;
    }
    if route == "/variables-echo" {
        return write_variables_echo(&mut stream, &request).await;
    }
    if route == "/invalid-json" {
        return write_simple(&mut stream, "200 OK", "application/json", br#"{"broken":"#).await;
    }
    if route == "/redirect-loop" {
        return write_redirect(&mut stream, 302, "/redirect-loop").await;
    }
    if route == "/redirect" {
        let status = request.query_u64("status", 302) as u16;
        let to = request.query_param("to").unwrap_or("/ok");
        return write_redirect(&mut stream, status, to).await;
    }
    if route == "/set-cookie" {
        let name = request.query_param("name").unwrap_or("session");
        let value = if request.query_param("hidden") == Some("1") {
            "cookie-secret-value-42"
        } else {
            request.query_param("value").unwrap_or("value")
        };
        let mut cookie = format!("{name}={value}");
        if let Some(path) = request.query_param("path") {
            cookie.push_str(&format!("; Path={path}"));
        }
        if let Some(domain) = request.query_param("domain") {
            cookie.push_str(&format!("; Domain={domain}"));
        }
        if let Some(max_age) = request.query_param("maxAge") {
            cookie.push_str(&format!("; Max-Age={max_age}"));
        }
        if request.query_param("secure") == Some("1") {
            cookie.push_str("; Secure");
        }
        if request.query_param("httpOnly") == Some("1") {
            cookie.push_str("; HttpOnly");
        }
        if let Some(same_site) = request.query_param("sameSite") {
            cookie.push_str(&format!("; SameSite={same_site}"));
        }
        return write_with_headers(
            &mut stream,
            "200 OK",
            "application/json",
            b"{\"ok\":true}",
            &[("Set-Cookie", &cookie)],
        )
        .await;
    }
    if route == "/retry" {
        let key = request.query_param("key").unwrap_or("default").to_owned();
        let fails = request.query_u64("fails", 1);
        let status = request.query_u64("status", 503) as u16;
        let attempts = {
            let mut guard = retry_counts()
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let entry = guard.entry(key).or_insert(0);
            *entry += 1;
            *entry
        };
        if (attempts as u64) <= fails {
            let body = format!("{{\"attempt\":{attempts},\"failed\":true}}");
            let retry_after = request
                .query_param("retryAfter")
                .map(|value| format!("Retry-After: {value}\r\n"))
                .unwrap_or_default();
            let headers = format!(
                "HTTP/1.1 {status} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{retry_after}Connection: close\r\n\r\n",
                reason_phrase(status),
                body.len()
            );
            stream.write_all(headers.as_bytes()).await?;
            stream.write_all(body.as_bytes()).await?;
            stream.flush().await?;
            return stream.shutdown().await;
        }
        let body = format!("{{\"attempt\":{attempts},\"failed\":false}}");
        return write_simple(&mut stream, "200 OK", "application/json", body.as_bytes()).await;
    }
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
    if route.starts_with("/builder-echo") {
        return write_builder_echo(&mut stream, &request).await;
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

async fn read_request<S>(stream: &mut S) -> io::Result<Option<ParsedRequest>>
where
    S: AsyncRead + Unpin,
{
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

fn decode_form_component(raw: &str) -> String {
    fn hex(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    }
    let bytes = raw.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                decoded.push(b' ');
                index += 1;
            }
            b'%' if index + 2 < bytes.len() => {
                match (hex(bytes[index + 1]), hex(bytes[index + 2])) {
                    (Some(high), Some(low)) => {
                        decoded.push((high << 4) | low);
                        index += 3;
                    }
                    _ => {
                        decoded.push(b'%');
                        index += 1;
                    }
                }
            }
            byte => {
                decoded.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

fn parse_form_body(body: &[u8]) -> Vec<(String, String)> {
    let text = String::from_utf8_lossy(body);
    if text.is_empty() {
        return Vec::new();
    }
    text.split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (decode_form_component(key), decode_form_component(value))
        })
        .collect()
}

async fn write_form_echo<S>(stream: &mut S, request: &ParsedRequest) -> io::Result<()>
where
    S: AsyncWrite + Unpin,
{
    let content_type = request
        .headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("content-type"))
        .map(|(_, value)| value.clone())
        .unwrap_or_default();
    let fields = parse_form_body(&request.body);
    if let Ok(encoded_fields) = serde_json::to_string(&fields) {
        println!(
            "[apix-test-server] form-echo decodedFields={encoded_fields} contentType={content_type}"
        );
    }
    let body = json!({
        "method": request.method,
        "path": request.path,
        "contentType": content_type,
        "rawBody": String::from_utf8_lossy(&request.body),
        "fields": fields,
    });
    write_simple(
        stream,
        "200 OK",
        "application/json",
        body.to_string().as_bytes(),
    )
    .await
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    output
}

async fn write_builder_echo<S>(stream: &mut S, request: &ParsedRequest) -> io::Result<()>
where
    S: AsyncWrite + Unpin,
{
    let headers: Vec<Vec<String>> = request
        .headers
        .iter()
        .map(|(key, value)| vec![key.clone(), value.clone()])
        .collect();
    let body = json!({
        "method": request.method,
        "path": request.path,
        "query": request.query,
        "headers": headers,
        "bodyHex": hex_encode(&request.body),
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

async fn write_echo<S>(stream: &mut S, request: &ParsedRequest) -> io::Result<()>
where
    S: AsyncWrite + Unpin,
{
    let headers: Vec<Vec<String>> = request
        .headers
        .iter()
        .map(|(key, value)| vec![key.clone(), value.clone()])
        .collect();
    let body = json!({
        "method": request.method,
        "path": request.path,
        "query": request.query,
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

async fn write_variables_echo<S>(stream: &mut S, request: &ParsedRequest) -> io::Result<()>
where
    S: AsyncWrite + Unpin,
{
    let headers: Vec<Vec<String>> = request
        .headers
        .iter()
        .map(|(key, value)| vec![key.clone(), value.clone()])
        .collect();
    let body = String::from_utf8_lossy(&request.body).into_owned();
    let env_header = request
        .headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("x-env-header"))
        .map(|(_, value)| value.clone())
        .unwrap_or_default();
    println!(
        "[apix-test-server] variables-echo query={} xEnvHeader={} body={}",
        request.query, env_header, body
    );
    let response = json!({
        "method": request.method,
        "path": request.path,
        "query": request.query,
        "headers": headers,
        "body": body,
        "bodyLength": request.body.len(),
    });
    write_simple(
        stream,
        "200 OK",
        "application/json",
        response.to_string().as_bytes(),
    )
    .await
}

async fn write_status<S>(stream: &mut S, code_text: &str) -> io::Result<()>
where
    S: AsyncWrite + Unpin,
{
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

async fn write_chunked<S>(stream: &mut S, request: &ParsedRequest) -> io::Result<()>
where
    S: AsyncWrite + Unpin,
{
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

async fn write_no_length<S>(stream: &mut S, request: &ParsedRequest) -> io::Result<()>
where
    S: AsyncWrite + Unpin,
{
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

async fn write_large<S>(stream: &mut S, request: &ParsedRequest) -> io::Result<()>
where
    S: AsyncWrite + Unpin,
{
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

async fn write_binary<S>(stream: &mut S, request: &ParsedRequest) -> io::Result<()>
where
    S: AsyncWrite + Unpin,
{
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

async fn write_stall_body<S>(stream: &mut S) -> io::Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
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

async fn wait_for_disconnect<S>(stream: &mut S)
where
    S: AsyncRead + Unpin,
{
    let mut buffer = [0_u8; 1];
    tokio::select! {
        _ = tokio::time::sleep(Duration::from_secs(60)) => {}
        _ = stream.read(&mut buffer) => {}
    }
}

async fn write_simple<S>(
    stream: &mut S,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> io::Result<()>
where
    S: AsyncWrite + Unpin,
{
    let headers = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(headers.as_bytes()).await?;
    stream.write_all(body).await?;
    stream.flush().await?;
    stream.shutdown().await
}

fn retry_counts() -> &'static Mutex<HashMap<String, u32>> {
    static COUNTS: OnceLock<Mutex<HashMap<String, u32>>> = OnceLock::new();
    COUNTS.get_or_init(|| Mutex::new(HashMap::new()))
}

async fn write_with_headers<S>(
    stream: &mut S,
    status: &str,
    content_type: &str,
    body: &[u8],
    extra_headers: &[(&str, &str)],
) -> io::Result<()>
where
    S: AsyncWrite + Unpin,
{
    let mut headers = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    for (name, value) in extra_headers {
        headers.push_str(&format!("{name}: {value}\r\n"));
    }
    headers.push_str("\r\n");
    stream.write_all(headers.as_bytes()).await?;
    stream.write_all(body).await?;
    stream.flush().await?;
    stream.shutdown().await
}

async fn write_redirect<S>(stream: &mut S, status: u16, location: &str) -> io::Result<()>
where
    S: AsyncWrite + Unpin,
{
    let status_line = format!("{status} {}", reason_phrase(status));
    write_with_headers(
        stream,
        &status_line,
        "text/plain",
        b"redirect",
        &[("Location", location)],
    )
    .await
}

fn reason_phrase(code: u16) -> &'static str {
    match code {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        307 => "Temporary Redirect",
        308 => "Permanent Redirect",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        418 => "I'm a teapot",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "Status",
    }
}
