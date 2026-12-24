//! Saved example request snapshot validation.

use super::*;

pub fn validate_saved_example_request_storage(request: &SavedExampleRequest) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if !is_supported_method(&request.method) {
        issues.push(FieldIssue::new(
            "method",
            "Method must be one of GET, POST, PUT, DELETE, PATCH, HEAD or OPTIONS",
        ));
    }
    if request.url.is_empty() {
        issues.push(FieldIssue::new("url", "URL is required"));
    } else if request.url.len() > limits::MAX_URL_BYTES {
        issues.push(FieldIssue::new(
            "url",
            format!("URL must be at most {} bytes", limits::MAX_URL_BYTES),
        ));
    }
    if request.headers.len() > limits::MAX_HEADERS {
        issues.push(FieldIssue::new(
            "headers",
            format!("At most {} header rows are allowed", limits::MAX_HEADERS),
        ));
    }
    for (index, header) in request.headers.iter().enumerate() {
        if !header.enabled {
            continue;
        }
        if header.key.is_empty() || header.key.chars().any(char::is_control) {
            issues.push(FieldIssue::new(
                format!("headers[{index}].key"),
                "Header names must not be empty or contain control characters",
            ));
        }
        if !is_valid_header_value(&header.value) {
            issues.push(FieldIssue::new(
                format!("headers[{index}].value"),
                "Header values must not contain CR, LF or NUL",
            ));
        }
    }
    if request.timeout_ms < limits::MIN_TIMEOUT_MS || request.timeout_ms > limits::MAX_TIMEOUT_MS {
        issues.push(FieldIssue::new(
            "timeoutMs",
            format!(
                "Timeout must be between {} and {} ms",
                limits::MIN_TIMEOUT_MS,
                limits::MAX_TIMEOUT_MS
            ),
        ));
    }
    if let Err(issue) = validate_request_auth_fields(request.auth_mode, &request.auth_ref, "") {
        issues.push(issue);
    }
    issues.extend(validate_request_extension_fields(
        &request.path_params,
        &request.multipart_fields,
        request.body_kind,
        &request.body,
        request.body_file_name.as_deref(),
        &request.graphql_variables,
        request.graphql_operation_name.as_deref(),
    ));
    issues.extend(validate_plain_variable_rows(
        &request.variables,
        "variables",
    ));
    if let Some(network) = &request.network {
        issues.extend(validate_request_network(network));
    }
    issues
}
