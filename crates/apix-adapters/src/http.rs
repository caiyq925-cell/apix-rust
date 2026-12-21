//! Streaming HTTP transport backed by reqwest. Timeouts and cancellation are driven by
//! the application pipeline so both connecting and downloading phases are interruptible.

use apix_core::domain::{error_codes, AppError};
use apix_core::ports::{HttpTransport, TransportError, TransportRequest, TransportResponse};
use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};

pub struct ReqwestTransport {
    client: reqwest::Client,
}

impl ReqwestTransport {
    /// Production transport with the default webpki trust store. No proxy, bounded redirects.
    pub fn new() -> Result<Self, AppError> {
        Self::build(None)
    }

    /// TEST-ONLY constructor seam: adds one extra trusted root certificate (DER) to this client.
    /// Production code always calls `new()`. There is no environment variable, CLI flag, UI
    /// option or runtime switch that can reach this seam or disable certificate verification.
    pub fn with_test_root_certificate_der(der: &[u8]) -> Result<Self, AppError> {
        let certificate = reqwest::Certificate::from_der(der)
            .map_err(|_| AppError::storage("Failed to parse test root certificate"))?;
        Self::build(Some(certificate))
    }

    fn build(extra_root: Option<reqwest::Certificate>) -> Result<Self, AppError> {
        let mut builder = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::limited(5));
        if let Some(certificate) = extra_root {
            builder = builder.add_root_certificate(certificate);
        }
        let client = builder
            .build()
            .map_err(|_| AppError::storage("Failed to initialize HTTP transport"))?;
        Ok(Self { client })
    }
}

/// Walks the error source chain looking for a rustls failure (certificate, handshake or TLS
/// protocol error), including rustls errors nested inside `std::io::Error` payloads (tokio-rustls
/// wraps them in `io::Error`, and `io::Error::source()` skips the immediate payload). Never
/// inspects or exposes error text, so classification cannot leak certificate details or URLs.
fn contains_tls_error(error: &reqwest::Error) -> bool {
    fn inspect(error: &(dyn std::error::Error + 'static), depth: u8) -> bool {
        if depth > 32 {
            return false;
        }
        if error.downcast_ref::<rustls::Error>().is_some() {
            return true;
        }
        if let Some(io_error) = error.downcast_ref::<std::io::Error>() {
            if let Some(inner) = io_error.get_ref() {
                if inspect(inner, depth + 1) {
                    return true;
                }
            }
        }
        error
            .source()
            .is_some_and(|source| inspect(source, depth + 1))
    }
    inspect(error, 0)
}

fn map_error(error: &reqwest::Error) -> TransportError {
    if error.is_timeout() {
        TransportError::new(error_codes::TIMEOUT, "Request timed out", true)
    } else if contains_tls_error(error) {
        // Fixed, sanitized message: no certificate chain, internal error text, URL/query,
        // headers or cookies may appear here.
        TransportError::new(error_codes::TLS_ERROR, "TLS handshake failed", false)
    } else if error.is_connect() {
        TransportError::new(
            error_codes::CONNECT_FAILED,
            "Unable to connect to the target",
            true,
        )
    } else {
        TransportError::new(error_codes::TRANSPORT_ERROR, "HTTP transport failed", true)
    }
}

#[async_trait]
impl HttpTransport for ReqwestTransport {
    async fn send(&self, request: TransportRequest) -> Result<TransportResponse, TransportError> {
        let method = reqwest::Method::from_bytes(request.method.as_bytes()).map_err(|_| {
            TransportError::new(error_codes::TRANSPORT_ERROR, "Invalid HTTP method", false)
        })?;
        let mut builder = self.client.request(method, &request.url);
        let mut headers = HeaderMap::new();
        for (key, value) in &request.headers {
            let name = HeaderName::from_bytes(key.as_bytes()).map_err(|_| {
                TransportError::new(
                    error_codes::TRANSPORT_ERROR,
                    "Invalid request header name",
                    false,
                )
            })?;
            let header_value = HeaderValue::from_str(value).map_err(|_| {
                TransportError::new(
                    error_codes::TRANSPORT_ERROR,
                    "Invalid request header value",
                    false,
                )
            })?;
            headers.append(name, header_value);
        }
        builder = builder.headers(headers);
        if let Some(body) = request.body {
            builder = builder.body(body);
        }
        let response = builder.send().await.map_err(|error| map_error(&error))?;
        let status = response.status().as_u16();
        let response_headers = response
            .headers()
            .iter()
            .map(|(name, value)| {
                (
                    name.as_str().to_owned(),
                    String::from_utf8_lossy(value.as_bytes()).into_owned(),
                )
            })
            .collect();
        let body = response.bytes_stream().map(|item| {
            item.map(|bytes| bytes.to_vec())
                .map_err(|error| map_error(&error))
        });
        Ok(TransportResponse {
            status,
            headers: response_headers,
            body: Box::pin(body),
        })
    }
}
