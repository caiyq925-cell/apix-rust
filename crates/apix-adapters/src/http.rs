//! Streaming HTTP transport backed by reqwest. Redirects are handled manually so cookies,
//! authorization stripping and method/body rewrites follow the workspace network settings.

use apix_core::domain::{error_codes, host_matches_pattern, normalize_host, AppError, ProxyMode};
use apix_core::ports::{
    HttpTransport, TransportError, TransportNetwork, TransportRequest, TransportResponse,
};
use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::redirect::Policy;

pub struct ReqwestTransport {
    test_root_der: Option<Vec<u8>>,
}

impl ReqwestTransport {
    pub fn new() -> Result<Self, AppError> {
        Ok(Self {
            test_root_der: None,
        })
    }

    /// TEST-ONLY constructor seam for existing TLS integration tests. Production requests use
    /// only per-workspace session memory certificates.
    pub fn with_test_root_certificate_der(der: &[u8]) -> Result<Self, AppError> {
        reqwest::Certificate::from_der(der)
            .map_err(|_| AppError::storage("Failed to parse test root certificate"))?;
        Ok(Self {
            test_root_der: Some(der.to_vec()),
        })
    }
}

fn tls_error() -> TransportError {
    TransportError::new(error_codes::TLS_ERROR, "TLS handshake failed", false)
}

fn build_client(
    network: &TransportNetwork,
    target_url: &str,
    test_root_der: Option<&[u8]>,
) -> Result<reqwest::Client, TransportError> {
    let settings = &network.settings;
    let mut builder = reqwest::Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .danger_accept_invalid_certs(settings.tls.insecure_skip_verify);
    if settings.proxy.mode == ProxyMode::Custom {
        let host = reqwest::Url::parse(target_url)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned))
            .unwrap_or_default();
        let bypass_proxy = settings
            .proxy
            .no_proxy
            .iter()
            .any(|pattern| host_matches_pattern(&host, pattern));
        if !bypass_proxy {
            if let Some(raw) = settings.proxy.url.as_deref() {
                let proxy = reqwest::Proxy::all(raw).map_err(|_| {
                    TransportError::new(
                        error_codes::TRANSPORT_ERROR,
                        "HTTP transport failed",
                        false,
                    )
                })?;
                builder = builder.proxy(proxy);
            }
        }
    }
    if let Some(der) = test_root_der {
        let certificate = reqwest::Certificate::from_der(der).map_err(|_| tls_error())?;
        builder = builder.add_root_certificate(certificate);
    }
    if let Some(pem) = network.ca_pem.as_deref() {
        let certificates =
            reqwest::Certificate::from_pem_bundle(pem.as_bytes()).map_err(|_| tls_error())?;
        if certificates.is_empty() {
            return Err(tls_error());
        }
        for certificate in certificates {
            builder = builder.add_root_certificate(certificate);
        }
    }
    if let Some(pem) = network.client_identity_pem.as_deref() {
        let identity = reqwest::Identity::from_pem(pem.as_bytes()).map_err(|_| tls_error())?;
        builder = builder.identity(identity);
    }
    builder.build().map_err(|_| {
        if network.ca_pem.is_some() || network.client_identity_pem.is_some() {
            tls_error()
        } else {
            TransportError::new(error_codes::TRANSPORT_ERROR, "HTTP transport failed", false)
        }
    })
}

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
        tls_error()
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

fn header_value(headers: &[(String, String)], name: &str) -> Option<String> {
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.clone())
}

fn remove_header(headers: &mut Vec<(String, String)>, name: &str) {
    headers.retain(|(key, _)| !key.eq_ignore_ascii_case(name));
}

fn has_manual_cookie(headers: &[(String, String)]) -> bool {
    headers
        .iter()
        .any(|(key, _)| key.eq_ignore_ascii_case("cookie"))
}

fn capture_set_cookies(
    network: &TransportNetwork,
    request_url: &str,
    headers: &[(String, String)],
) {
    let Some(jar_handle) = &network.cookie_jar else {
        return;
    };
    if !network.settings.cookie_jar.enabled {
        return;
    }
    let allowlist = &network.settings.cookie_jar.domains_allowlist;
    let Ok(mut jar) = jar_handle.lock() else {
        return;
    };
    for (key, value) in headers {
        if key.eq_ignore_ascii_case("set-cookie") {
            jar.process_set_cookie(request_url, value, allowlist, network.now);
        }
    }
}

fn build_headers(
    base: &[(String, String)],
    auto_cookie: Option<String>,
) -> Result<HeaderMap, TransportError> {
    let mut headers = HeaderMap::new();
    for (key, value) in base {
        if key.eq_ignore_ascii_case("host") || key.eq_ignore_ascii_case("proxy-authorization") {
            continue;
        }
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
    if let Some(cookie) = auto_cookie {
        let value = HeaderValue::from_str(&cookie).map_err(|_| {
            TransportError::new(
                error_codes::TRANSPORT_ERROR,
                "Invalid request header value",
                false,
            )
        })?;
        headers.append(reqwest::header::COOKIE, value);
    }
    Ok(headers)
}

#[async_trait]
impl HttpTransport for ReqwestTransport {
    async fn send(&self, request: TransportRequest) -> Result<TransportResponse, TransportError> {
        let network = request.network;
        let settings = &network.settings;
        let mut method = request.method;
        let mut url = request.url;
        let mut headers = request.headers;
        let mut body = request.body;
        let mut manual_cookie_active = has_manual_cookie(&headers);
        let mut redirects: u32 = 0;
        loop {
            let manual_cookie = manual_cookie_active;
            let auto_cookie = if manual_cookie {
                None
            } else if let Some(jar_handle) = &network.cookie_jar {
                if settings.cookie_jar.enabled {
                    jar_handle.lock().ok().and_then(|jar| {
                        jar.cookie_header_for(
                            &url,
                            &settings.cookie_jar.domains_allowlist,
                            network.now,
                        )
                    })
                } else {
                    None
                }
            } else {
                None
            };
            let client = build_client(&network, &url, self.test_root_der.as_deref())?;
            let method_value = reqwest::Method::from_bytes(method.as_bytes()).map_err(|_| {
                TransportError::new(error_codes::TRANSPORT_ERROR, "Invalid HTTP method", false)
            })?;
            let mut builder = client.request(method_value, &url);
            builder = builder.headers(build_headers(&headers, auto_cookie)?);
            if let Some(payload) = body.clone() {
                builder = builder.body(payload);
            }
            let response = builder.send().await.map_err(|error| map_error(&error))?;
            let status = response.status().as_u16();
            let response_headers: Vec<(String, String)> = response
                .headers()
                .iter()
                .map(|(name, value)| {
                    (
                        name.as_str().to_owned(),
                        String::from_utf8_lossy(value.as_bytes()).into_owned(),
                    )
                })
                .collect();
            capture_set_cookies(&network, &url, &response_headers);

            let is_redirect = matches!(status, 301 | 302 | 303 | 307 | 308);
            if is_redirect && settings.follow_redirects && redirects < settings.max_redirects {
                if let Some(location) = header_value(&response_headers, "location") {
                    if let Ok(current) = reqwest::Url::parse(&url) {
                        if let Ok(next) = current.join(location.trim()) {
                            if matches!(next.scheme(), "http" | "https") {
                                let cross_host = normalize_host(current.host_str().unwrap_or(""))
                                    != normalize_host(next.host_str().unwrap_or(""));
                                let old_method = method.clone();
                                if (301..=303).contains(&status)
                                    && !settings.preserve_method_on_redirect
                                    && !old_method.eq_ignore_ascii_case("HEAD")
                                {
                                    method = "GET".to_owned();
                                    body = None;
                                    remove_header(&mut headers, "content-length");
                                    remove_header(&mut headers, "content-type");
                                    remove_header(&mut headers, "transfer-encoding");
                                }
                                if cross_host {
                                    if !settings.preserve_authorization_on_cross_host {
                                        remove_header(&mut headers, "authorization");
                                    }
                                    if manual_cookie_active {
                                        remove_header(&mut headers, "cookie");
                                        manual_cookie_active = false;
                                    }
                                }
                                remove_header(&mut headers, "proxy-authorization");
                                if settings.remove_referer_on_redirect {
                                    remove_header(&mut headers, "referer");
                                }
                                url = next.to_string();
                                redirects += 1;
                                continue;
                            }
                        }
                    }
                }
            }
            let body_stream = response.bytes_stream().map(|item| {
                item.map(|bytes| bytes.to_vec())
                    .map_err(|error| map_error(&error))
            });
            return Ok(TransportResponse {
                status,
                headers: response_headers,
                body: Box::pin(body_stream),
            });
        }
    }
}
