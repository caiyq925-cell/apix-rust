//! Safe cURL export for the current request draft. Secrets are never resolved or printed.

use super::sanitize::{
    import_header_is_sensitive, is_sensitive_data_key, is_variable_placeholder,
    redact_sensitive_data_value, redact_sensitive_query_value, sanitize_graphql_variables_payload,
    sanitize_json_payload, sanitize_raw_payload, REDACTED,
};
use super::sanitize_xml::sanitize_xml_payload;
use super::url_query::{
    project_template_url_with_query, project_url_with_query, redact_import_url,
};
use super::{
    build_graphql_body, export_invalid, is_valid_header_name, is_valid_header_value, AuthMode,
    BodyKind, ImportDiagnostic, ImportSource, KeyValue, MappingCategory, RequestDraft,
};

pub const AUTH_NOT_EXPORTED_CODE: &str = "AUTH_NOT_EXPORTED";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurlExport {
    pub curl: String,
    pub redacted_fields: Vec<String>,
    pub diagnostics: Vec<ImportDiagnostic>,
    pub auth_not_exported: bool,
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn push_unique(output: &mut Vec<String>, value: String) {
    if !output.contains(&value) {
        output.push(value);
    }
}

fn redact_query_rows(rows: &[KeyValue], redacted_fields: &mut Vec<String>) -> Vec<KeyValue> {
    rows.iter()
        .map(|row| {
            let mut copy = row.clone();
            if redact_sensitive_query_value(&row.key, &mut copy.value) {
                push_unique(redacted_fields, format!("url.query.{}", row.key));
            }
            copy
        })
        .collect()
}

fn record_body_redactions(fields: &[String], prefix: &str, redacted_fields: &mut Vec<String>) {
    for field in fields {
        let path = if prefix.is_empty() {
            field.clone()
        } else {
            format!("{prefix}.{field}")
        };
        push_unique(redacted_fields, path);
    }
}

fn redact_header_rows(
    headers: &[KeyValue],
    redacted_fields: &mut Vec<String>,
    diagnostics: &mut Vec<ImportDiagnostic>,
) -> Vec<KeyValue> {
    let mut output = Vec::new();
    for header in headers.iter().filter(|row| row.enabled) {
        if !is_valid_header_name(&header.key) {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::TargetConstraint,
                format!("headers.{}", header.key),
                "Header name cannot be represented in cURL and was omitted",
            ));
            continue;
        }
        if !is_valid_header_value(&header.value) || header.value.contains('\u{0000}') {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::TargetConstraint,
                format!("headers.{}", header.key),
                "Header value contains control characters and was omitted",
            ));
            continue;
        }
        let mut row = header.clone();
        if import_header_is_sensitive(&header.key) && !header.value.is_empty() {
            row.value = "[REDACTED]".to_owned();
            push_unique(redacted_fields, format!("headers.{}", header.key));
        }
        output.push(row);
    }
    output
}

fn has_enabled_header(headers: &[KeyValue], name: &str) -> bool {
    headers
        .iter()
        .any(|row| row.enabled && row.key.eq_ignore_ascii_case(name))
}

fn export_body(
    draft: &RequestDraft,
    headers: &[KeyValue],
    redacted_fields: &mut Vec<String>,
    diagnostics: &mut Vec<ImportDiagnostic>,
) -> Vec<String> {
    let mut args = Vec::new();
    let add_content_type = |value: &str, args: &mut Vec<String>| {
        if !has_enabled_header(headers, "content-type")
            && !has_enabled_header(headers, "Content-Type")
        {
            args.push("-H".to_owned());
            args.push(shell_quote(&format!("Content-Type: {value}")));
        }
    };
    let content_type = headers
        .iter()
        .find(|row| row.enabled && row.key.eq_ignore_ascii_case("content-type"))
        .map(|row| row.value.clone());
    match draft.body_kind {
        BodyKind::None => {}
        BodyKind::Json => {
            add_content_type("application/json", &mut args);
            let payload = sanitize_json_payload(&draft.body, "body", diagnostics);
            record_body_redactions(&payload.redacted_fields, "body", redacted_fields);
            args.push("--data-raw".to_owned());
            args.push(shell_quote(&payload.text));
        }
        BodyKind::Raw => {
            let payload =
                sanitize_raw_payload(&draft.body, content_type.as_deref(), "body", diagnostics);
            record_body_redactions(&payload.redacted_fields, "body", redacted_fields);
            args.push("--data-raw".to_owned());
            args.push(shell_quote(&payload.text));
        }
        BodyKind::Xml => {
            add_content_type("application/xml; charset=utf-8", &mut args);
            let payload = sanitize_xml_payload(&draft.body, "body", diagnostics);
            record_body_redactions(&payload.redacted_fields, "body", redacted_fields);
            args.push("--data-raw".to_owned());
            args.push(shell_quote(&payload.text));
        }
        BodyKind::FormUrlEncoded => {
            add_content_type("application/x-www-form-urlencoded", &mut args);
            for field in draft.form_fields.iter().filter(|row| row.enabled) {
                let mut value = field.value.clone();
                if redact_sensitive_data_value(&field.key, &mut value) {
                    push_unique(redacted_fields, format!("formFields.{}", field.key));
                }
                args.push("--data-urlencode".to_owned());
                args.push(shell_quote(&format!("{}={value}", field.key)));
            }
        }
        BodyKind::FormData => {
            let mut mentioned_file = false;
            for field in draft.multipart_fields.iter().filter(|row| row.enabled) {
                match field.kind {
                    super::MultipartFieldKind::Text => {
                        let mut value = field.value.clone();
                        if is_sensitive_data_key(&field.key)
                            && !value.is_empty()
                            && !is_variable_placeholder(&value)
                        {
                            value = REDACTED.to_owned();
                            push_unique(redacted_fields, format!("multipartFields.{}", field.key));
                        }
                        args.push("-F".to_owned());
                        args.push(shell_quote(&format!("{}={value}", field.key)));
                    }
                    super::MultipartFieldKind::File => {
                        let file_name = field.file_name.as_deref().unwrap_or("file.bin");
                        args.push("-F".to_owned());
                        args.push(shell_quote(&format!("{}=@{}", field.key, file_name)));
                        if !mentioned_file {
                            mentioned_file = true;
                            diagnostics.push(ImportDiagnostic::new(
                                MappingCategory::TargetConstraint,
                                "multipartFields",
                                "Multipart file fields export as @filename; choose the local file before running cURL",
                            ));
                        }
                    }
                }
            }
        }
        BodyKind::Graphql => {
            add_content_type("application/json", &mut args);
            let variables = sanitize_graphql_variables_payload(
                &draft.graphql_variables,
                "graphqlVariables",
                diagnostics,
            );
            if variables.changed && variables.redacted_fields.is_empty() {
                push_unique(redacted_fields, "graphqlVariables".to_owned());
            }
            record_body_redactions(
                &variables.redacted_fields,
                "graphqlVariables",
                redacted_fields,
            );
            match build_graphql_body(
                &draft.body,
                &variables.text,
                draft.graphql_operation_name.as_deref(),
            ) {
                Ok(body) => {
                    let text = String::from_utf8_lossy(&body).into_owned();
                    args.push("--data-raw".to_owned());
                    args.push(shell_quote(&text));
                }
                Err(_) => diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::TargetConstraint,
                    "body",
                    "GraphQL body is incomplete and was omitted from cURL",
                )),
            }
        }
        BodyKind::Binary => {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Unsupported,
                "body",
                "Binary body is not embedded in cURL; select the file manually",
            ));
        }
    }
    args
}

/// Exports a request draft (saved or unsaved) as a shell-safe cURL command.
pub fn export_request_curl(draft: &RequestDraft) -> Result<CurlExport, super::AppError> {
    if draft.method.trim().is_empty() {
        return Err(export_invalid("Request method is missing"));
    }
    if draft.url.trim().is_empty() {
        return Err(export_invalid("Request URL is missing"));
    }
    let mut redacted_fields = Vec::new();
    let mut diagnostics = Vec::new();
    let mut auth_not_exported = false;

    if draft.auth_ref.is_some() || draft.auth_mode == Some(AuthMode::Config) {
        auth_not_exported = true;
        diagnostics.push(ImportDiagnostic::new(
            MappingCategory::UnrecognizedAuth,
            "auth",
            format!(
                "{AUTH_NOT_EXPORTED_CODE}: request authentication configuration is not resolved; configure it manually"
            ),
        ));
        push_unique(&mut redacted_fields, "auth".to_owned());
    }

    let path_url = match super::replace_path_placeholders(&draft.url, &draft.path_params) {
        Ok(value) => value,
        Err(_) => {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::TargetConstraint,
                "pathParams",
                "Path placeholder values are incomplete; cURL keeps the original placeholders",
            ));
            draft.url.clone()
        }
    };
    let export_query = redact_query_rows(&draft.query, &mut redacted_fields);
    let projected_url = project_url_with_query(&path_url, &export_query)
        .unwrap_or_else(|| project_template_url_with_query(&path_url, &export_query));
    let (without_userinfo, stripped) = super::strip_url_userinfo(&projected_url);
    if stripped {
        push_unique(&mut redacted_fields, "url.userinfo".to_owned());
    }
    let safe_url = redact_import_url(&without_userinfo);
    if safe_url != without_userinfo {
        push_unique(&mut redacted_fields, "url.query".to_owned());
    }

    let headers = redact_header_rows(&draft.headers, &mut redacted_fields, &mut diagnostics);
    let mut args = vec![
        "curl".to_owned(),
        "-X".to_owned(),
        shell_quote(&draft.method),
    ];
    if draft.network.as_ref().and_then(|net| net.follow_redirects) == Some(true) {
        args.push("-L".to_owned());
    }
    if draft
        .network
        .as_ref()
        .and_then(|net| net.tls_insecure_skip_verify)
        == Some(true)
    {
        args.push("-k".to_owned());
    }
    if draft
        .network
        .as_ref()
        .and_then(|net| net.retry_max_attempts)
        .is_some_and(|n| n > 1)
    {
        diagnostics.push(ImportDiagnostic::new(
            MappingCategory::TargetConstraint,
            "network.retry",
            "Request retry settings are not represented in cURL",
        ));
    }
    for header in &headers {
        args.push("-H".to_owned());
        args.push(shell_quote(&format!("{}: {}", header.key, header.value)));
    }
    args.extend(export_body(
        draft,
        &headers,
        &mut redacted_fields,
        &mut diagnostics,
    ));
    args.push(shell_quote(&safe_url));
    let mut curl = args.join(" ");
    if auth_not_exported {
        curl = format!(
            "# {AUTH_NOT_EXPORTED_CODE}: configure request authentication manually\n{curl}"
        );
    }
    Ok(CurlExport {
        curl,
        redacted_fields,
        diagnostics,
        auth_not_exported,
    })
}

/// Convenience for source-key generation from a draft; secrets are represented only by a hash.
pub fn curl_source_key(draft: &RequestDraft) -> ImportSource {
    let mut fields: Vec<&str> = vec![draft.method.as_str(), draft.url.as_str()];
    let header_names: Vec<String> = draft
        .headers
        .iter()
        .filter(|row| row.enabled && import_header_is_sensitive(&row.key))
        .map(|row| row.key.to_ascii_lowercase())
        .collect();
    let non_sensitive: Vec<String> = draft
        .headers
        .iter()
        .filter(|row| row.enabled && !import_header_is_sensitive(&row.key))
        .map(|row| format!("{}:{}", row.key.to_ascii_lowercase(), row.value))
        .collect();
    let header_join = non_sensitive.join(";");
    fields.push(&header_join);
    let sensitive_join = header_names.join(";");
    fields.push(&sensitive_join);
    let body_hash = super::stable_hash_hex(&[draft.body.as_str(), &draft.graphql_variables]);
    fields.push(&body_hash);
    let digest = super::stable_hash_hex(&fields);
    ImportSource::new(super::ImportFormat::Curl, format!("curl:{digest}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        ImportFormat, KeyValue, MultipartField, MultipartFieldKind, RequestHooks, RequestNetwork,
    };

    fn draft() -> RequestDraft {
        RequestDraft {
            id: None,
            name: None,
            method: "POST".into(),
            url: "https://example.test/users/{id}".into(),
            query: vec![
                KeyValue::enabled("a", "1"),
                KeyValue::enabled("token", "secret"),
                KeyValue {
                    key: "off".into(),
                    value: "x".into(),
                    enabled: false,
                },
            ],
            headers: vec![
                KeyValue::enabled("Accept", "application/json"),
                KeyValue::enabled("Authorization", "Bearer top-secret"),
            ],
            body_kind: BodyKind::FormUrlEncoded,
            body: String::new(),
            form_fields: vec![KeyValue::enabled("name", "value")],
            path_params: vec![KeyValue::enabled("id", "42")],
            multipart_fields: vec![],
            body_file_name: None,
            graphql_variables: String::new(),
            graphql_operation_name: None,
            variables: vec![],
            hooks: RequestHooks::default(),
            timeout_ms: 30_000,
            base_revision: None,
            auth_mode: Some(AuthMode::Config),
            auth_ref: Some("auth-1".into()),
            network: Some(RequestNetwork {
                follow_redirects: Some(true),
                tls_insecure_skip_verify: Some(true),
                ..RequestNetwork::default()
            }),
        }
    }

    #[test]
    fn shell_quote_handles_single_quotes_backslashes_and_newlines_roundtrip_safe() {
        assert_eq!(shell_quote("a'b"), "'a'\\''b'");
        assert_eq!(shell_quote("a\\b"), "'a\\b'");
        assert_eq!(shell_quote("a\nb"), "'a\nb'");
        assert_eq!(shell_quote(""), "''");
    }

    #[test]
    fn export_uses_normalized_url_ignores_disabled_and_redacts_secrets() {
        let exported = export_request_curl(&draft()).unwrap();
        assert!(exported
            .curl
            .contains("https://example.test/users/42?a=1&token=[REDACTED]"));
        assert!(!exported.curl.contains("secret"));
        assert!(!exported.curl.contains("off=x"));
        assert!(exported.curl.contains("Authorization: [REDACTED]"));
        assert!(exported.curl.contains("-L"));
        assert!(exported.curl.contains("-k"));
        assert!(exported.curl.contains("--data-urlencode 'name=value'"));
        assert!(exported.curl.contains("AUTH_NOT_EXPORTED"));
        assert!(exported.auth_not_exported);
        assert!(exported
            .redacted_fields
            .iter()
            .any(|field| field == "headers.Authorization"));
        assert!(exported
            .redacted_fields
            .iter()
            .any(|field| field == "url.query.token"));
        assert!(exported
            .diagnostics
            .iter()
            .any(|diag| diag.message.contains(AUTH_NOT_EXPORTED_CODE)));
    }

    #[test]
    fn export_supports_graphql_json_and_multipart_file_placeholders() {
        let mut request = draft();
        request.auth_ref = None;
        request.auth_mode = None;
        request.network = None;
        request.body_kind = BodyKind::Graphql;
        request.body = "query { viewer { id } }".into();
        request.graphql_variables = "{\"a\":1}".into();
        let graphql = export_request_curl(&request).unwrap();
        assert!(graphql.curl.contains("Content-Type: application/json"));
        assert!(graphql.curl.contains("--data-raw"));
        assert!(graphql.curl.contains("viewer"));
        assert!(!graphql.auth_not_exported);

        request.body_kind = BodyKind::FormData;
        request.multipart_fields = vec![
            MultipartField {
                key: "note".into(),
                kind: MultipartFieldKind::Text,
                value: "hello 'world'".into(),
                file_name: None,
                content_type: None,
                enabled: true,
            },
            MultipartField {
                key: "upload".into(),
                kind: MultipartFieldKind::File,
                value: String::new(),
                file_name: Some("a.bin".into()),
                content_type: None,
                enabled: true,
            },
        ];
        let multipart = export_request_curl(&request).unwrap();
        assert!(multipart.curl.contains("note=hello '\\''world'\\''"));
        assert!(multipart.curl.contains("upload=@a.bin"));
        assert!(multipart
            .diagnostics
            .iter()
            .any(|diag| diag.category == MappingCategory::TargetConstraint));
    }

    #[test]
    fn export_rejects_missing_url_or_method_and_handles_binary_placeholder() {
        let mut request = draft();
        request.url = "   ".into();
        assert!(export_request_curl(&request).is_err());
        request.url = "https://example.test/x".into();
        request.method = String::new();
        assert!(export_request_curl(&request).is_err());
        request.method = "POST".into();
        request.body_kind = BodyKind::Binary;
        let exported = export_request_curl(&request).unwrap();
        assert!(exported
            .diagnostics
            .iter()
            .any(|diag| diag.category == MappingCategory::Unsupported));
        assert!(!exported.curl.contains("--data"));
    }

    #[test]
    fn template_urls_are_exported_without_duplicating_query_rows() {
        let mut request = draft();
        request.auth_ref = None;
        request.auth_mode = None;
        request.network = None;
        request.url = "{{baseUrl}}/users".into();
        request.path_params.clear();
        request.query = vec![
            KeyValue::enabled("q", "one two"),
            KeyValue {
                key: "off".into(),
                value: "x".into(),
                enabled: false,
            },
        ];
        let exported = export_request_curl(&request).unwrap();
        assert!(
            exported.curl.contains("'{{baseUrl}}/users?q=one+two'"),
            "{}",
            exported.curl
        );
        assert_eq!(curl_source_key(&request).kind, ImportFormat::Curl);
    }
}
