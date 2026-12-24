//! XML sensitive element/attribute redaction shared by import adapters and cURL export.

use super::sanitize::{
    is_sensitive_data_key, is_variable_placeholder, push_sensitive_diag, push_unique,
    sanitize_json_payload, sanitize_text_assignments, SanitizedPayload, REDACTED,
};
use super::ImportDiagnostic;

const MAX_XML_DEPTH: usize = 8;
const CDATA_PREFIX: &str = "<![CDATA[";

fn sanitize_xml_tag(tag: &str, force_sensitive: bool) -> (String, Vec<String>) {
    let chars: Vec<char> = tag.chars().collect();
    let len = chars.len();
    if len < 3 || chars[0] != '<' {
        return (tag.to_owned(), Vec::new());
    }
    let mut index = 1usize;
    if chars.get(index) == Some(&'/')
        || chars.get(index) == Some(&'!')
        || chars.get(index) == Some(&'?')
    {
        return (tag.to_owned(), Vec::new());
    }
    let name_start = index;
    while index < len && !chars[index].is_whitespace() && chars[index] != '>' && chars[index] != '/'
    {
        index += 1;
    }
    let mut output: String = chars[..index].iter().collect();
    let mut fields = Vec::new();
    let body_end = if chars.last() == Some(&'>') {
        len - 1
    } else {
        len
    };
    while index < body_end {
        if chars[index].is_whitespace() || chars[index] == '/' {
            output.push(chars[index]);
            index += 1;
            continue;
        }
        let name_start = index;
        while index < body_end
            && !chars[index].is_whitespace()
            && !matches!(chars[index], '=' | '/' | '>')
        {
            index += 1;
        }
        let name: String = chars[name_start..index].iter().collect();
        output.push_str(&name);
        while index < body_end && chars[index].is_whitespace() {
            output.push(chars[index]);
            index += 1;
        }
        if index >= body_end || chars[index] != '=' {
            if index == name_start {
                output.push(chars[index]);
                index += 1;
            }
            continue;
        }
        output.push('=');
        index += 1;
        while index < body_end && chars[index].is_whitespace() {
            output.push(chars[index]);
            index += 1;
        }
        if index >= body_end {
            break;
        }
        if chars[index] == '"' || chars[index] == '\'' {
            let quote = chars[index];
            output.push(quote);
            index += 1;
            let value_start = index;
            while index < body_end && chars[index] != quote {
                index += 1;
            }
            let value: String = chars[value_start..index].iter().collect();
            if (force_sensitive || is_sensitive_data_key(&name))
                && !value.is_empty()
                && !is_variable_placeholder(&value)
            {
                output.push_str(REDACTED);
                push_unique(&mut fields, name);
            } else {
                output.push_str(&value);
            }
            if index < body_end {
                output.push(quote);
                index += 1;
            }
        } else {
            let value_start = index;
            while index < body_end
                && !chars[index].is_whitespace()
                && !matches!(chars[index], '/' | '>')
            {
                index += 1;
            }
            let value: String = chars[value_start..index].iter().collect();
            if (force_sensitive || is_sensitive_data_key(&name))
                && !value.is_empty()
                && !is_variable_placeholder(&value)
            {
                output.push_str(REDACTED);
                push_unique(&mut fields, name);
            } else {
                output.push_str(&value);
            }
        }
    }
    if body_end < len {
        output.push(chars[body_end]);
    }
    let _ = name_start;
    (output, fields)
}

fn looks_like_xml(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut index = 0usize;
    while index + 1 < bytes.len() {
        if bytes[index] == b'<' {
            let next = bytes[index + 1];
            if next.is_ascii_alphabetic() || matches!(next, b'/' | b'!' | b'?') {
                return text[index + 1..].contains('>');
            }
        }
        index += 1;
    }
    false
}

fn wrap_cdata(content: &str) -> String {
    let mut output = String::with_capacity(content.len() + CDATA_PREFIX.len() + 3);
    output.push_str(CDATA_PREFIX);
    output.push_str(&content.replace("]]>", "]]]]><![CDATA[>"));
    output.push_str("]]>");
    output
}

/// Scans one opaque XML segment (CDATA, comment, processing instruction or declaration) using
/// the same JSON/text-assignment sanitizers as ordinary bodies. Returns the sanitized inner text
/// and the sensitive field names that were redacted.
fn sanitize_opaque_content(
    content: &str,
    depth: usize,
    opaque_label: &str,
) -> (String, Vec<String>) {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return (content.to_owned(), Vec::new());
    }
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        let mut local_diagnostics = Vec::new();
        let payload = sanitize_json_payload(content, "xmlOpaque", &mut local_diagnostics);
        return (payload.text, payload.redacted_fields);
    }
    if looks_like_xml(trimmed) {
        if depth >= MAX_XML_DEPTH {
            return (REDACTED.to_owned(), vec![opaque_label.to_owned()]);
        }
        return sanitize_xml_inner(content, depth + 1);
    }
    sanitize_text_assignments(content)
}

/// Collects sensitive field names from a DOCTYPE/ENTITY declaration. Entity values are never
/// reported; only declaration names and `key=value` / `key:value` field names are returned.
fn push_declaration_fields(content: &str, fields: &mut Vec<String>) {
    let (_, assignment_fields) = sanitize_text_assignments(content);
    for field in assignment_fields {
        push_unique(fields, field);
    }
    let unquoted = content.replace(['"', '\''], " ");
    let (_, quoted_fields) = sanitize_text_assignments(&unquoted);
    for field in quoted_fields {
        push_unique(fields, field);
    }
    let lower = content.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut search = 0usize;
    while let Some(offset) = lower[search..].find("entity") {
        let start = search + offset;
        let after = start + 6;
        let boundary_before =
            start == 0 || (!bytes[start - 1].is_ascii_alphanumeric() && bytes[start - 1] != b'_');
        let boundary_after =
            after >= bytes.len() || (!bytes[after].is_ascii_alphanumeric() && bytes[after] != b'_');
        if boundary_before && boundary_after {
            let mut cursor = after;
            while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            if cursor < bytes.len() && bytes[cursor] == b'%' {
                cursor += 1;
                while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                    cursor += 1;
                }
            }
            let name_start = cursor;
            while cursor < bytes.len()
                && (bytes[cursor].is_ascii_alphanumeric()
                    || matches!(bytes[cursor], b'_' | b'-' | b'.' | b':'))
            {
                cursor += 1;
            }
            let name = &content[name_start..cursor];
            if !name.is_empty() && is_sensitive_data_key(name) {
                push_unique(fields, name.to_owned());
            }
        }
        search = after;
    }
}

fn sanitize_xml_inner(raw: &str, depth: usize) -> (String, Vec<String>) {
    let mut output = String::with_capacity(raw.len());
    let mut fields = Vec::new();
    let mut index = 0usize;
    let len = raw.len();
    while index < len {
        if raw[index..].starts_with("<!--") {
            if let Some(end) = raw[index + 4..].find("-->") {
                let content_end = index + 4 + end;
                let content = &raw[index + 4..content_end];
                let (sanitized, mut opaque_fields) =
                    sanitize_opaque_content(content, depth, "comment");
                if sanitized == content {
                    output.push_str(&raw[index..content_end + 3]);
                } else {
                    output.push_str("<!--");
                    output.push_str(&sanitized);
                    output.push_str("-->");
                }
                fields.append(&mut opaque_fields);
                index = content_end + 3;
            } else {
                let content = &raw[index + 4..];
                let (sanitized, mut opaque_fields) =
                    sanitize_opaque_content(content, depth, "comment");
                output.push_str("<!--");
                output.push_str(&sanitized);
                fields.append(&mut opaque_fields);
                break;
            }
            continue;
        }
        if raw[index..].starts_with(CDATA_PREFIX) {
            if let Some(end) = raw[index + CDATA_PREFIX.len()..].find("]]>") {
                let content_end = index + CDATA_PREFIX.len() + end;
                let content = &raw[index + CDATA_PREFIX.len()..content_end];
                let (sanitized, mut opaque_fields) =
                    sanitize_opaque_content(content, depth, "cdata");
                if sanitized == content {
                    output.push_str(&raw[index..content_end + 3]);
                } else {
                    output.push_str(&wrap_cdata(&sanitized));
                }
                fields.append(&mut opaque_fields);
                index = content_end + 3;
            } else {
                let content = &raw[index + CDATA_PREFIX.len()..];
                let (sanitized, mut opaque_fields) =
                    sanitize_opaque_content(content, depth, "cdata");
                output.push_str(&wrap_cdata(&sanitized));
                fields.append(&mut opaque_fields);
                break;
            }
            continue;
        }
        if raw[index..].starts_with("<?") {
            let rest = &raw[index + 2..];
            let (content_end, stop, terminator) = if let Some(offset) = rest.find("?>") {
                let content_end = index + 2 + offset;
                (content_end, content_end + 2, "?>")
            } else if let Some(offset) = rest.find('>') {
                let content_end = index + 2 + offset;
                (content_end, content_end + 1, ">")
            } else {
                (len, len, "")
            };
            let content = &raw[index + 2..content_end];
            let (sanitized, mut opaque_fields) =
                sanitize_opaque_content(content, depth, "processingInstruction");
            if sanitized == content {
                output.push_str(&raw[index..stop]);
            } else {
                output.push_str("<?");
                output.push_str(&sanitized);
                output.push_str(terminator);
            }
            fields.append(&mut opaque_fields);
            index = stop;
            continue;
        }
        if raw[index..].starts_with("<!") {
            let content_start = index + 2;
            let bytes = raw.as_bytes();
            let mut cursor = content_start;
            let mut quote: Option<u8> = None;
            let mut bracket_depth = 0usize;
            while cursor < len {
                let byte = bytes[cursor];
                if let Some(active) = quote {
                    if byte == active {
                        quote = None;
                    }
                } else if byte == b'"' || byte == b'\'' {
                    quote = Some(byte);
                } else if byte == b'[' {
                    bracket_depth += 1;
                } else if byte == b']' {
                    bracket_depth = bracket_depth.saturating_sub(1);
                } else if byte == b'>' && bracket_depth == 0 {
                    break;
                }
                cursor += 1;
            }
            let content_end = cursor.min(len);
            let stop = if cursor < len { cursor + 1 } else { len };
            let content = &raw[content_start..content_end];
            let (_, mut declaration_fields) =
                sanitize_opaque_content(content, depth, "declaration");
            push_declaration_fields(content, &mut declaration_fields);
            fields.append(&mut declaration_fields);
            index = stop;
            continue;
        }
        if raw.as_bytes()[index] == b'<' {
            let mut cursor = index + 1;
            let mut quote: Option<u8> = None;
            while cursor < len {
                let byte = raw.as_bytes()[cursor];
                if let Some(active) = quote {
                    if byte == active {
                        quote = None;
                    }
                } else if byte == b'"' || byte == b'\'' {
                    quote = Some(byte);
                } else if byte == b'>' {
                    break;
                }
                cursor += 1;
            }
            if cursor >= len {
                let (sanitized, mut tail_fields) = sanitize_text_assignments(&raw[index..]);
                output.push_str(&sanitized);
                fields.append(&mut tail_fields);
                break;
            }
            let tag = &raw[index..=cursor];
            let inner = tag[1..tag.len() - 1].trim();
            if inner.starts_with('!') || inner.starts_with('?') || inner.starts_with('/') {
                output.push_str(tag);
                index = cursor + 1;
                continue;
            }
            let self_closing = inner.ends_with('/');
            let name_part = inner.trim_end_matches('/').trim_start();
            let name_end = name_part
                .find(|ch: char| ch.is_whitespace())
                .unwrap_or(name_part.len());
            let qname = &name_part[..name_end];
            let local = qname.rsplit(':').next().unwrap_or(qname);
            let sensitive_local = !local.is_empty()
                && is_sensitive_data_key(local)
                && !local.eq_ignore_ascii_case("xml");
            let (sanitized_tag, attr_fields) =
                sanitize_xml_tag(tag, self_closing && sensitive_local);
            let mut local_fields = attr_fields;
            output.push_str(&sanitized_tag);
            index = cursor + 1;
            if self_closing || !sensitive_local {
                fields.append(&mut local_fields);
                continue;
            }
            let lower_rest = raw[index..].to_ascii_lowercase();
            let closing_needle = format!("</{}", qname.to_ascii_lowercase());
            if let Some(position) = lower_rest.find(&closing_needle) {
                let content_end = index + position;
                let content = &raw[index..content_end];
                if !is_variable_placeholder(content.trim()) && !content.trim().is_empty() {
                    output.push_str(REDACTED);
                    push_unique(&mut local_fields, local.to_owned());
                } else {
                    output.push_str(content);
                }
                let close_end = raw[content_end..]
                    .find('>')
                    .map(|offset| content_end + offset + 1)
                    .unwrap_or(len);
                output.push_str(&raw[content_end..close_end]);
                index = close_end;
                fields.append(&mut local_fields);
                continue;
            }
            push_unique(&mut local_fields, local.to_owned());
            output.push_str(REDACTED);
            index = raw[index..]
                .find('<')
                .map(|offset| index + offset)
                .unwrap_or(len);
            fields.append(&mut local_fields);
            continue;
        }
        let next = raw[index..]
            .find('<')
            .map(|offset| index + offset)
            .unwrap_or(len);
        let (sanitized, text_fields) = sanitize_text_assignments(&raw[index..next]);
        output.push_str(&sanitized);
        fields.extend(text_fields);
        index = next;
    }
    (output, fields)
}

/// Sanitizes XML elements/attributes with sensitive names (`<password>`, `apiKey="..."`, ...)
/// and applies textual assignment redaction to text nodes.
pub fn sanitize_xml_payload(
    raw: &str,
    source_path: &str,
    diagnostics: &mut Vec<ImportDiagnostic>,
) -> SanitizedPayload {
    let (text, fields) = sanitize_xml_inner(raw, 0);
    let unique_fields = dedupe(fields);
    let changed = text != raw;
    push_sensitive_diag(&unique_fields, source_path, diagnostics);
    SanitizedPayload {
        text,
        redacted_fields: unique_fields,
        changed,
        parsed_json: false,
    }
}

fn dedupe(fields: Vec<String>) -> Vec<String> {
    let mut output = Vec::new();
    for field in fields {
        push_unique(&mut output, field);
    }
    output
}
