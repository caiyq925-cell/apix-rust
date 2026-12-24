//! cURL command parser. Supports common flags, quoting, continuations and safe mapping only.

use apix_core::domain::{
    curl_source_key, has_forbidden_control, import_invalid, import_too_large,
    is_sensitive_data_key, is_supported_method, is_valid_media_type, normalize_method,
    project_template_url_with_query, redact_import_url, sanitize_form_rows, sanitize_json_payload,
    sanitize_raw_payload, sanitize_xml_payload, AppError, BodyKind, ImportDiagnostic, ImportFormat,
    ImportPlanInput, KeyValue, MappingCategory, MultipartField, MultipartFieldKind, ParsedImport,
    RequestDraft, RequestHooks, RequestNetwork,
};

use super::{
    assemble_report, default_collection_name, finalize_item, normalize_query_with_diagnostics,
    push_header, sanitize_single_name, single_text,
};

#[derive(Debug, Default)]
struct ParsedCurl {
    method: Option<String>,
    url: Option<String>,
    headers: Vec<(String, String)>,
    data_parts: Vec<String>,
    urlencoded_fields: Vec<KeyValue>,
    forms: Vec<MultipartField>,
    json_requested: bool,
    get_mode: bool,
    head_requested: bool,
    follow_redirects: bool,
    insecure: bool,
    timeout_ms: Option<u64>,
    diagnostics: Vec<ImportDiagnostic>,
}

fn strip_leading_comments(raw: &str) -> &str {
    let mut offset = 0usize;
    for line in raw.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            offset += line.len();
        } else {
            break;
        }
    }
    &raw[offset..]
}

fn tokenize(raw: &str) -> Result<Vec<String>, AppError> {
    let raw = strip_leading_comments(raw);
    let chars: Vec<char> = raw.chars().collect();
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut index = 0usize;
    let mut quote: Option<char> = None;
    let mut at_line_start = true;
    while index < chars.len() {
        let ch = chars[index];
        match quote {
            Some('\'') => {
                if ch == '\'' {
                    quote = None;
                } else {
                    current.push(ch);
                }
                index += 1;
            }
            Some('"') => {
                if ch == '\\' {
                    if let Some(next) = chars.get(index + 1).copied() {
                        if next == '\n' {
                            index += 2;
                            continue;
                        }
                        if next == '\r' && chars.get(index + 2) == Some(&'\n') {
                            index += 3;
                            continue;
                        }
                        if matches!(next, '"' | '\\' | '$' | '`') {
                            current.push(next);
                            index += 2;
                            continue;
                        }
                    }
                    current.push(ch);
                    index += 1;
                } else if ch == '"' {
                    quote = None;
                    index += 1;
                } else {
                    current.push(ch);
                    index += 1;
                }
            }
            _ => {
                if ch == '\\' {
                    let next = chars.get(index + 1).copied();
                    if next == Some('\n') {
                        index += 2;
                        continue;
                    }
                    if next == Some('\r') && chars.get(index + 2) == Some(&'\n') {
                        index += 3;
                        continue;
                    }
                    if let Some(next) = next {
                        current.push(next);
                        index += 2;
                    } else {
                        index += 1;
                    }
                } else if ch == '\'' || ch == '"' {
                    quote = Some(ch);
                    index += 1;
                } else if ch.is_whitespace() {
                    if !current.is_empty() {
                        tokens.push(std::mem::take(&mut current));
                    }
                    if ch == '\n' {
                        at_line_start = true;
                    }
                    index += 1;
                } else if ch == '#' && current.is_empty() && at_line_start {
                    while index < chars.len() && chars[index] != '\n' {
                        index += 1;
                    }
                } else {
                    at_line_start = false;
                    current.push(ch);
                    index += 1;
                }
            }
        }
    }
    if quote.is_some() {
        return Err(import_invalid("cURL command contains an unclosed quote"));
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    Ok(tokens)
}

fn split_short_attached(token: &str) -> Option<(&'static str, &str)> {
    for (short, long) in [
        ("-X", "-X"),
        ("-H", "-H"),
        ("-d", "-d"),
        ("-F", "-F"),
        ("-u", "-u"),
        ("-A", "-A"),
        ("-e", "-e"),
        ("-m", "-m"),
        ("-x", "-x"),
    ] {
        if let Some(rest) = token.strip_prefix(short) {
            if !rest.is_empty() {
                return Some((long, rest));
            }
        }
    }
    None
}

fn parse_seconds_to_ms(raw: &str) -> Option<u64> {
    let seconds: f64 = raw.parse().ok()?;
    if !seconds.is_finite() || seconds <= 0.0 {
        return None;
    }
    let ms = (seconds * 1000.0).round();
    if !(1.0..=300_000.0).contains(&ms) {
        return None;
    }
    Some(ms as u64)
}

fn parse_form_spec(
    spec: &str,
    literal: bool,
    diagnostics: &mut Vec<ImportDiagnostic>,
) -> Option<MultipartField> {
    let (key, rest) = spec.split_once('=')?;
    let key = key.trim();
    if key.is_empty() {
        return None;
    }
    let mut pieces = rest.split(';');
    let first = pieces.next().unwrap_or("");
    let mut file_name: Option<String> = None;
    let mut content_type: Option<String> = None;
    for option in pieces {
        let option = option.trim();
        if option.is_empty() {
            continue;
        }
        if let Some(value) = option.strip_prefix("type=") {
            if is_valid_media_type(value) {
                content_type = Some(value.to_owned());
            } else {
                diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::TargetConstraint,
                    "multipartFields",
                    format!(
                        "Multipart field '{key}' has an invalid Content-Type and it was omitted"
                    ),
                ));
            }
        } else if let Some(value) = option.strip_prefix("filename=") {
            file_name = sanitize_single_name(value);
        } else if option.starts_with("headers=") || option.starts_with("encoder=") {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Partial,
                "multipartFields",
                format!("Multipart field '{key}' option was not imported"),
            ));
        } else if !literal {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Unsupported,
                "multipartFields",
                format!("Multipart field '{key}' has an unsupported form option"),
            ));
        }
    }
    if !literal && (first.starts_with('@') || first.starts_with('<')) {
        let raw_path = first[1..].split(',').next().unwrap_or("");
        let derived = raw_path.rsplit(['/', '\\']).next().unwrap_or(raw_path);
        let valid_name = file_name.or_else(|| sanitize_single_name(derived));
        diagnostics.push(ImportDiagnostic::new(
            MappingCategory::Partial,
            "multipartFields",
            format!("Multipart file field '{key}' was imported disabled; choose the local file manually"),
        ));
        return Some(MultipartField {
            key: key.to_owned(),
            kind: MultipartFieldKind::File,
            value: String::new(),
            file_name: valid_name,
            content_type,
            enabled: false,
        });
    }
    let mut value = first.to_owned();
    if is_sensitive_data_key(key) {
        value = "[REDACTED]".to_owned();
        diagnostics.push(ImportDiagnostic::new(
            MappingCategory::UnrecognizedAuth,
            "multipartFields",
            format!("Sensitive multipart field '{key}' was redacted"),
        ));
    }
    Some(MultipartField {
        key: key.to_owned(),
        kind: MultipartFieldKind::Text,
        value,
        file_name: None,
        content_type,
        enabled: true,
    })
}

fn take_value(
    tokens: &[String],
    index: &mut usize,
    value: Option<String>,
    flag: &str,
) -> Result<String, AppError> {
    if let Some(value) = value {
        return Ok(value);
    }
    *index += 1;
    tokens
        .get(*index)
        .cloned()
        .ok_or_else(|| import_invalid(format!("cURL option {flag} requires a value")))
}

fn handle_option(
    tokens: &[String],
    index: &mut usize,
    flag: &str,
    attached: Option<String>,
    parsed: &mut ParsedCurl,
) -> Result<(), AppError> {
    match flag {
        "-X" | "--request" => {
            let value = take_value(tokens, index, attached, flag)?;
            parsed.method = Some(normalize_method(&value));
        }
        "--url" => {
            let value = take_value(tokens, index, attached, flag)?;
            parsed.url = Some(value);
        }
        "-H" | "--header" => {
            let value = take_value(tokens, index, attached, flag)?;
            if value.starts_with('@') {
                parsed.diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::Unsupported,
                    "headers",
                    "Header file reference (@file) was not read; add headers manually",
                ));
            } else if let Some((key, val)) = value.split_once(':') {
                parsed
                    .headers
                    .push((key.trim().to_owned(), val.trim().to_owned()));
            } else if let Some(key) = value.strip_suffix(';') {
                parsed.headers.push((key.trim().to_owned(), String::new()));
            } else {
                parsed.diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::TargetConstraint,
                    "headers",
                    "Header without ':' was omitted",
                ));
            }
        }
        "-d" | "--data" | "--data-ascii" | "--data-binary" => {
            let value = take_value(tokens, index, attached, flag)?;
            if value.starts_with('@') {
                parsed.diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::Unsupported,
                    "body",
                    "Data file reference was not read; select or paste the body manually",
                ));
            } else {
                parsed.data_parts.push(value);
            }
        }
        "--data-raw" => {
            let value = take_value(tokens, index, attached, flag)?;
            parsed.data_parts.push(value);
        }
        "--data-urlencode" => {
            let value = take_value(tokens, index, attached, flag)?;
            let file_ref = value.starts_with('@') || (!value.contains('=') && value.contains('@'));
            if file_ref {
                parsed.diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::Unsupported,
                    "body",
                    "URL-encoded data file reference was not read",
                ));
            } else if let Some((key, content)) = value.split_once('=') {
                let mut row = KeyValue::enabled(key, content);
                if is_sensitive_data_key(&row.key) {
                    row.value = "[REDACTED]".into();
                    parsed.diagnostics.push(ImportDiagnostic::new(
                        MappingCategory::UnrecognizedAuth,
                        "body",
                        format!("Sensitive form field '{}' was redacted", row.key),
                    ));
                }
                parsed.urlencoded_fields.push(row);
            } else {
                parsed.data_parts.push(value);
            }
        }
        "-F" | "--form" | "--form-string" => {
            let value = take_value(tokens, index, attached, flag)?;
            let literal = flag == "--form-string";
            if let Some(field) = parse_form_spec(&value, literal, &mut parsed.diagnostics) {
                if parsed.forms.len() >= apix_core::domain::limits::MAX_MULTIPART_FIELDS {
                    return Err(import_too_large(
                        "cURL form fields exceed the 32-field limit",
                    ));
                }
                parsed.forms.push(field);
            } else {
                parsed.diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::TargetConstraint,
                    "multipartFields",
                    "Malformed multipart form field was omitted",
                ));
            }
        }
        "--json" => {
            let value = take_value(tokens, index, attached, flag)?;
            if value.starts_with('@') {
                parsed.diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::Unsupported,
                    "body",
                    "JSON file reference was not read; paste the JSON body manually",
                ));
            } else {
                parsed.json_requested = true;
                parsed.data_parts.push(value);
            }
        }
        "-G" | "--get" => parsed.get_mode = true,
        "-I" | "--head" => parsed.head_requested = true,
        "-L" | "--location" => parsed.follow_redirects = true,
        "-k" | "--insecure" => parsed.insecure = true,
        "--compressed" => parsed.diagnostics.push(ImportDiagnostic::new(
            MappingCategory::TargetConstraint,
            "network",
            "Compressed response flag is not represented in the imported request",
        )),
        "-u" | "--user" => {
            let _ = take_value(tokens, index, attached, flag)?;
            parsed.diagnostics.push(ImportDiagnostic::new(
                MappingCategory::UnrecognizedAuth,
                "auth",
                "cURL user credentials were omitted; configure authentication manually",
            ));
        }
        "-b" | "--cookie" => {
            let _ = take_value(tokens, index, attached, flag)?;
            parsed.diagnostics.push(ImportDiagnostic::new(
                MappingCategory::UnrecognizedAuth,
                "auth",
                "Cookie value was omitted; configure Cookie or authentication manually",
            ));
        }
        "-c" | "--cookie-jar" | "-o" | "--output" => {
            let _ = take_value(tokens, index, attached, flag)?;
            parsed.diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Unsupported,
                "curl",
                format!("cURL option {flag} writes files and is not supported"),
            ));
        }
        "-x" | "--proxy" => {
            let _ = take_value(tokens, index, attached, flag)?;
            parsed.diagnostics.push(ImportDiagnostic::new(
                MappingCategory::TargetConstraint,
                "network",
                "Proxy URL is not imported as a per-request override",
            ));
        }
        "--proxy-user" => {
            let _ = take_value(tokens, index, attached, flag)?;
            parsed.diagnostics.push(ImportDiagnostic::new(
                MappingCategory::UnrecognizedAuth,
                "network",
                "Proxy credentials were omitted; configure network settings manually",
            ));
        }
        "-m" | "--max-time" => {
            let value = take_value(tokens, index, attached, flag)?;
            if let Some(ms) = parse_seconds_to_ms(&value) {
                parsed.timeout_ms = Some(ms);
            } else {
                parsed.diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::TargetConstraint,
                    "timeoutMs",
                    "cURL timeout is outside the supported request timeout range",
                ));
            }
        }
        "--connect-timeout" => {
            let _ = take_value(tokens, index, attached, flag)?;
            parsed.diagnostics.push(ImportDiagnostic::new(
                MappingCategory::TargetConstraint,
                "timeoutMs",
                "Connect timeout is not represented separately",
            ));
        }
        "-A" | "--user-agent" => {
            let value = take_value(tokens, index, attached, flag)?;
            parsed.headers.push(("User-Agent".into(), value));
        }
        "-e" | "--referer" => {
            let value = take_value(tokens, index, attached, flag)?;
            parsed.headers.push(("Referer".into(), value));
        }
        "-T" | "--upload-file" => {
            let _ = take_value(tokens, index, attached, flag)?;
            parsed.diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Unsupported,
                "body",
                "Upload file reference was not read; configure the body manually",
            ));
        }
        "-s" | "--silent" | "-S" | "--show-error" | "-v" | "--verbose" | "-i" | "--include"
        | "-f" | "--fail" | "--fail-with-body" | "-N" | "--no-buffer" | "-#" | "--progress-bar" => {
        }
        _ => parsed.diagnostics.push(ImportDiagnostic::new(
            MappingCategory::Unsupported,
            "curl",
            format!("Unsupported cURL option {flag}"),
        )),
    }
    Ok(())
}

fn parse_tokens(tokens: &[String]) -> Result<ParsedCurl, AppError> {
    let mut parsed = ParsedCurl::default();
    let mut index = 0usize;
    if tokens.first().map(String::as_str) == Some("$") {
        index = 1;
    }
    if tokens.get(index).map(String::as_str) == Some("curl") {
        index += 1;
    }
    while index < tokens.len() {
        let token = tokens[index].clone();
        if token.starts_with('-') && token != "-" {
            let (flag, attached) = if let Some((flag, rest)) = split_short_attached(&token) {
                (flag.to_owned(), Some(rest.to_owned()))
            } else if let Some((flag, rest)) = token.split_once('=') {
                if flag.starts_with("--") {
                    (flag.to_owned(), Some(rest.to_owned()))
                } else {
                    (token.clone(), None)
                }
            } else {
                (token.clone(), None)
            };
            handle_option(tokens, &mut index, &flag, attached, &mut parsed)?;
        } else if parsed.url.is_none() {
            parsed.url = Some(token);
        } else {
            parsed.diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Unsupported,
                "curl",
                "Extra positional argument in cURL command was ignored",
            ));
        }
        index += 1;
    }
    Ok(parsed)
}

fn header_value<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

fn build_draft(
    parsed: ParsedCurl,
    diagnostics: &mut Vec<ImportDiagnostic>,
) -> Result<RequestDraft, AppError> {
    let ParsedCurl {
        method,
        url,
        headers: raw_headers,
        data_parts,
        urlencoded_fields,
        forms,
        json_requested,
        get_mode,
        head_requested,
        follow_redirects,
        insecure,
        timeout_ms,
        diagnostics: _,
    } = parsed;
    let raw_url = url
        .as_deref()
        .ok_or_else(|| import_invalid("cURL command has no URL"))?;
    if has_forbidden_control(raw_url) {
        return Err(import_invalid(
            "cURL URL contains forbidden control characters",
        ));
    }
    let content_type = header_value(&raw_headers, "content-type").map(str::to_ascii_lowercase);
    let mut data_parts = data_parts;
    let mut urlencoded_fields = urlencoded_fields;
    let mut forms = forms;
    let mut get_query: Vec<KeyValue> = Vec::new();
    let mut body_kind = BodyKind::None;
    let mut body = String::new();
    let mut form_fields: Vec<KeyValue> = Vec::new();
    let mut multipart_fields: Vec<MultipartField> = Vec::new();

    if get_mode {
        if !data_parts.is_empty() {
            let joined = data_parts.join("&");
            get_query.extend(apix_core::domain::parse_form_pairs(&joined));
            data_parts.clear();
        }
        get_query.append(&mut urlencoded_fields);
    }

    if !forms.is_empty() {
        body_kind = BodyKind::FormData;
        let has_file = forms
            .iter()
            .any(|field| field.kind == MultipartFieldKind::File);
        if has_file {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Partial,
                "multipartFields",
                "Multipart form imported; file fields require manual selection",
            ));
        }
        multipart_fields = std::mem::take(&mut forms);
    } else if !urlencoded_fields.is_empty() && data_parts.is_empty() && !json_requested {
        body_kind = BodyKind::FormUrlEncoded;
        form_fields = std::mem::take(&mut urlencoded_fields);
    } else if !data_parts.is_empty() {
        let joined = data_parts.join("&");
        let is_json_ct = content_type
            .as_deref()
            .is_some_and(|ct| ct.starts_with("application/json") || ct.contains("+json"));
        let is_form_ct = content_type
            .as_deref()
            .is_some_and(apix_core::domain::is_form_urlencoded_content_type);
        let is_xml_ct = content_type.as_deref().is_some_and(|ct| ct.contains("xml"));
        let trimmed = joined.trim_start();
        let looks_json = trimmed.starts_with('{') || trimmed.starts_with('[');
        if json_requested || is_json_ct || (content_type.is_none() && looks_json) {
            let payload = sanitize_json_payload(&joined, "body", diagnostics);
            body = payload.text;
            if payload.parsed_json {
                body_kind = BodyKind::Json;
            } else {
                body_kind = BodyKind::Raw;
                diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::Partial,
                    "body",
                    "JSON body is not valid JSON; imported as sanitized raw text",
                ));
            }
        } else if is_xml_ct {
            body_kind = BodyKind::Xml;
            body = sanitize_xml_payload(&joined, "body", diagnostics).text;
        } else if is_form_ct || (content_type.is_none() && joined.contains('=')) {
            body_kind = BodyKind::FormUrlEncoded;
            form_fields = apix_core::domain::parse_form_pairs(&joined);
        } else {
            body_kind = BodyKind::Raw;
            body = sanitize_raw_payload(&joined, content_type.as_deref(), "body", diagnostics).text;
        }
    } else if !urlencoded_fields.is_empty() {
        body_kind = BodyKind::FormUrlEncoded;
        form_fields = std::mem::take(&mut urlencoded_fields);
    }
    if body_kind == BodyKind::FormUrlEncoded {
        if let Some(ct) = &content_type {
            if !apix_core::domain::is_form_urlencoded_content_type(ct) {
                diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::Partial,
                    "body",
                    "Content-Type header conflicts with imported form body",
                ));
            }
        }
        sanitize_form_rows(&mut form_fields, "body", diagnostics);
    }
    let mut headers = Vec::new();
    for (key, value) in raw_headers {
        push_header(&mut headers, diagnostics, "headers", &key, &value, true);
    }
    if json_requested {
        if !headers
            .iter()
            .any(|row| row.key.eq_ignore_ascii_case("content-type"))
        {
            headers.push(KeyValue::enabled("Content-Type", "application/json"));
        }
        if !headers
            .iter()
            .any(|row| row.key.eq_ignore_ascii_case("accept"))
        {
            headers.push(KeyValue::enabled("Accept", "application/json"));
        }
    }
    let (base_url, mut rows, _preview) =
        normalize_query_with_diagnostics(raw_url, &[], "url", diagnostics)?;
    rows.extend(get_query);
    let method = method.unwrap_or_else(|| {
        if head_requested {
            "HEAD".into()
        } else if get_mode {
            "GET".into()
        } else if body_kind != BodyKind::None {
            "POST".into()
        } else {
            "GET".into()
        }
    });
    if !is_supported_method(&method) {
        diagnostics.push(ImportDiagnostic::new(
            MappingCategory::TargetConstraint,
            "method",
            format!("Method {method} is not supported by APIX"),
        ));
    }
    let network = if follow_redirects || insecure {
        Some(RequestNetwork {
            follow_redirects: follow_redirects.then_some(true),
            tls_insecure_skip_verify: insecure.then_some(true),
            ..RequestNetwork::default()
        })
    } else {
        None
    };
    Ok(RequestDraft {
        id: None,
        name: None,
        method,
        url: base_url,
        query: rows,
        headers,
        body_kind,
        body,
        form_fields,
        path_params: Vec::new(),
        multipart_fields,
        body_file_name: None,
        graphql_variables: String::new(),
        graphql_operation_name: None,
        variables: Vec::new(),
        hooks: RequestHooks::default(),
        timeout_ms: timeout_ms.unwrap_or(30_000),
        base_revision: None,
        auth_mode: None,
        auth_ref: None,
        network,
    })
}

pub(super) fn parse(input: &ImportPlanInput) -> Result<ParsedImport, AppError> {
    let (text, source_name) = single_text(input)?;
    let tokens = tokenize(&text)?;
    if tokens.is_empty() {
        return Err(import_invalid("cURL command is empty"));
    }
    let mut parsed = parse_tokens(&tokens)?;
    let mut diagnostics = std::mem::take(&mut parsed.diagnostics);
    let draft = build_draft(parsed, &mut diagnostics)?;
    let preview_url = redact_import_url(&project_template_url_with_query(&draft.url, &draft.query));
    let mut item = finalize_item(
        "item-1".into(),
        "curl".into(),
        &format!("{} {}", draft.method, url_path_for_name(&draft.url)),
        Some(draft.clone()),
        preview_url,
        Vec::new(),
        diagnostics,
        true,
    );
    item.source = Some(curl_source_key(&draft));
    let collection_name = default_collection_name(input.display_name.as_deref(), "cURL Import");
    let report = assemble_report(std::slice::from_ref(&item), Vec::new());
    Ok(ParsedImport {
        format: ImportFormat::Curl,
        version: "curl".into(),
        source_name,
        collection_name,
        items: vec![item],
        collection_variables: Vec::new(),
        variables_to_confirm: Vec::new(),
        report,
    })
}

fn url_path_for_name(raw_url: &str) -> String {
    let without_query = raw_url.split(['?', '#']).next().unwrap_or(raw_url);
    if let Some(index) = without_query.find("://") {
        let rest = &without_query[index + 3..];
        if let Some(slash) = rest.find('/') {
            return rest[slash..].to_owned();
        }
    }
    without_query.to_owned()
}
