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
    pub fn new() -> Result<Self, AppError> {
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::limited(5))
            .build()
            .map_err(|_| AppError::storage("Failed to initialize HTTP transport"))?;
        Ok(Self { client })
    }
}

fn map_error(error: &reqwest::Error) -> TransportError {
    if error.is_timeout() {
        TransportError::new(error_codes::TIMEOUT, "Request timed out", true)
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
