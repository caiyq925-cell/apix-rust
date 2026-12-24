use super::*;

#[test]
fn detects_common_api_key_header_shapes_without_false_positives() {
    for name in [
        "Authorization",
        "Proxy-Authorization",
        "Cookie",
        "Set-Cookie",
        "X-Goog-Api-Key",
        "Ocp-Apim-Subscription-Key",
        "X-Subscription-Key",
        "X-Auth-Key",
        "X-Functions-Key",
        "Api-Key",
        "Api_Key",
        "X-Api-Token",
    ] {
        assert!(is_sensitive_header_name(name), "expected sensitive: {name}");
    }
    for name in [
        "Accept",
        "Content-Type",
        "X-Request-ID",
        "User-Agent",
        "Referer",
        "X-Trace",
        "X-Disabled",
    ] {
        assert!(!is_sensitive_header_name(name), "expected normal: {name}");
    }
}

#[test]
fn detects_sensitive_data_keys_and_keeps_ordinary_fields() {
    for key in [
        "password",
        "passwd",
        "token",
        "apiKey",
        "api_key",
        "x-api-key",
        "client_secret",
        "authorization",
        "cookie",
        "credential",
        "signature",
        "key",
    ] {
        assert!(is_sensitive_data_key(key), "expected sensitive: {key}");
    }
    for key in ["user", "name", "email", "keyboard", "monkey", "baseUrl"] {
        assert!(!is_sensitive_data_key(key), "expected ordinary: {key}");
    }
    assert!(!is_sensitive_header_name("X-Request-ID"));
}

#[test]
fn redacts_json_recursively_preserving_placeholders() {
    let mut diagnostics = Vec::new();
    let raw = r#"{"user":"a","password":"SECRET-JSON","nested":{"apiKey":"KEY-SECRET","token":"{{token}}"},"list":[{"secret":"LIST-SECRET"}]}"#;
    let result = sanitize_json_payload(raw, "body", &mut diagnostics);
    assert!(result.parsed_json && result.changed);
    assert!(!result.text.contains("SECRET-JSON"));
    assert!(!result.text.contains("KEY-SECRET"));
    assert!(!result.text.contains("LIST-SECRET"));
    assert!(result.text.contains("{{token}}"));
    assert!(result.text.contains(r#""user":"a""#));
    assert!(result.redacted_fields.contains(&"password".to_owned()));
    assert!(result.redacted_fields.contains(&"nested.apiKey".to_owned()));
    assert!(diagnostics
        .iter()
        .all(|diag| !diag.message.contains("SECRET")));
    assert!(diagnostics
        .iter()
        .any(|diag| diag.category == MappingCategory::UnrecognizedAuth));
}

#[test]
fn malformed_json_fallback_redacts_literal_values() {
    let mut diagnostics = Vec::new();
    let result = sanitize_json_payload(
        r#"{"password":"INVALID-SECRET","user":"a""#,
        "body",
        &mut diagnostics,
    );
    assert!(!result.parsed_json);
    assert!(!result.text.contains("INVALID-SECRET"));
    assert!(result.text.contains("[REDACTED]"));
    assert!(result.text.contains(r#""user":"a""#));
}

#[test]
fn form_like_missing_mime_text_is_redacted_and_ordinary_preserved() {
    let mut diagnostics = Vec::new();
    let result = sanitize_raw_payload(
        "password=FORM-SECRET&user=a&token={{token}}",
        None,
        "body",
        &mut diagnostics,
    );
    assert!(!result.text.contains("FORM-SECRET"));
    assert!(result.text.contains("password=[REDACTED]"));
    assert!(result.text.contains("token={{token}}"));
    assert!(result.text.contains("user=a"));
}

#[test]
fn xml_elements_and_attributes_are_redacted() {
    let mut diagnostics = Vec::new();
    let raw = r#"<root apiKey="XML-ATTR" user="a"><password>XML-ELEM</password><name>Ada</name><token>{{token}}</token></root>"#;
    let result = sanitize_xml_payload(raw, "body", &mut diagnostics);
    assert!(!result.text.contains("XML-ATTR"));
    assert!(!result.text.contains("XML-ELEM"));
    assert!(result.text.contains(r#"apiKey="[REDACTED]""#));
    assert!(result.text.contains("<password>[REDACTED]</password>"));
    assert!(result.text.contains("<name>Ada</name>"));
    assert!(result.text.contains("<token>{{token}}</token>"));
}

#[test]
fn graphql_variables_are_recursively_redacted_or_cleared() {
    let mut diagnostics = Vec::new();
    let result = sanitize_graphql_variables_payload(
        r#"{"password":"GQL-SECRET","input":{"token":"GQL-NESTED"},"name":"a"}"#,
        "graphqlVariables",
        &mut diagnostics,
    );
    assert!(!result.text.contains("GQL-SECRET"));
    assert!(!result.text.contains("GQL-NESTED"));
    assert!(result.text.contains(r#""name":"a""#));
    assert!(result.parsed_json);

    let mut invalid_diag = Vec::new();
    let cleared = sanitize_graphql_variables_payload(
        "{bad json password=BAD",
        "graphqlVariables",
        &mut invalid_diag,
    );
    assert_eq!(cleared.text, "{}");
    assert!(!cleared.text.contains("BAD"));
    assert!(invalid_diag
        .iter()
        .any(|diag| diag.category == MappingCategory::TargetConstraint));
}

#[test]
fn raw_assignment_scanner_redacts_quoted_colon_and_equals_forms() {
    let (text, fields) = sanitize_text_assignments(
        r#"Authorization: Bearer AUTH-SECRET
password=RAW-SECRET&user=a
{"token": "TEXT-SECRET", "name": "ok"}"#,
    );
    for secret in ["AUTH-SECRET", "RAW-SECRET", "TEXT-SECRET"] {
        assert!(!text.contains(secret), "leaked {secret}: {text}");
    }
    assert!(text.contains("user=a"));
    assert!(text.contains(r#""name": "ok""#));
    assert!(fields.contains(&"password".to_owned()));
}

#[test]
fn form_rows_and_query_rows_share_unified_rules() {
    let mut rows = vec![
        KeyValue::enabled("password", "ROW-SECRET"),
        KeyValue::enabled("user", "a"),
        KeyValue::enabled("token", "{{token}}"),
    ];
    let mut diagnostics = Vec::new();
    sanitize_form_rows(&mut rows, "form", &mut diagnostics);
    assert_eq!(rows[0].value, "[REDACTED]");
    assert_eq!(rows[1].value, "a");
    assert_eq!(rows[2].value, "{{token}}");

    let mut query = vec![
        KeyValue::enabled("token", "QUERY-SECRET"),
        KeyValue::enabled("q", "1"),
        KeyValue::enabled("api_key", "KEY-SECRET"),
    ];
    let redacted = sanitize_import_query_rows(&mut query);
    assert_eq!(query[0].value, "[REDACTED]");
    assert_eq!(query[1].value, "1");
    assert_eq!(query[2].value, "[REDACTED]");
    assert!(redacted.contains(&"token".to_owned()));
    assert!(redacted.contains(&"api_key".to_owned()));
}

#[test]
fn xml_cdata_is_sanitized_by_shape_and_ordinary_content_is_preserved() {
    let mut diagnostics = Vec::new();
    let form = sanitize_xml_payload(
        "<root><![CDATA[password=CDATA-FORM-SECRET&user=a]]></root>",
        "body",
        &mut diagnostics,
    );
    assert!(!form.text.contains("CDATA-FORM-SECRET"));
    assert!(form.text.contains("<![CDATA[password=[REDACTED]&user=a]]>"));
    assert!(form.redacted_fields.contains(&"password".to_owned()));

    let mut json_diag = Vec::new();
    let json = sanitize_xml_payload(
        r#"<root><![CDATA[{"token":"CDATA-JSON-SECRET","name":"Ada"}]]></root>"#,
        "body",
        &mut json_diag,
    );
    assert!(!json.text.contains("CDATA-JSON-SECRET"));
    assert!(json.text.contains("<![CDATA["));
    assert!(json.text.contains(r#""name":"Ada""#));
    assert!(json.text.contains("[REDACTED]"));
    assert!(json_diag
        .iter()
        .any(|diag| diag.category == MappingCategory::UnrecognizedAuth));

    let mut nested_diag = Vec::new();
    let nested = sanitize_xml_payload(
        "<root><![CDATA[<inner><token>CDATA-XML-SECRET</token><name>Ada</name></inner>]]></root>",
        "body",
        &mut nested_diag,
    );
    assert!(!nested.text.contains("CDATA-XML-SECRET"));
    assert!(nested.text.contains("<![CDATA["));
    assert!(nested.text.contains("<name>Ada</name>"));
    assert!(nested.text.contains("[REDACTED]"));

    let ordinary = "<root><![CDATA[hello world]]></root>";
    let ordinary_result = sanitize_xml_payload(ordinary, "body", &mut Vec::new());
    assert_eq!(ordinary_result.text, ordinary);
    assert!(!ordinary_result.changed);

    let ordinary_form = "<note><![CDATA[user=a]]></note>";
    let ordinary_form_result = sanitize_xml_payload(ordinary_form, "body", &mut Vec::new());
    assert_eq!(ordinary_form_result.text, ordinary_form);
    assert!(!ordinary_form_result.changed);

    let ordinary_comment = r#"<?xml version="1.0"?><note><!-- ordinary note -->ok</note>"#;
    let ordinary_comment_result = sanitize_xml_payload(ordinary_comment, "body", &mut Vec::new());
    assert_eq!(ordinary_comment_result.text, ordinary_comment);
    assert!(!ordinary_comment_result.changed);
}

#[test]
fn xml_comments_processing_instructions_and_doctype_are_sanitized_or_omitted() {
    let mut diagnostics = Vec::new();
    let raw = r#"<root><!-- password=COMMENT-SECRET --><?note token="PI-SECRET"?><name>Ada</name></root>"#;
    let result = sanitize_xml_payload(raw, "body", &mut diagnostics);
    assert!(!result.text.contains("COMMENT-SECRET"));
    assert!(!result.text.contains("PI-SECRET"));
    assert!(result.text.contains("<!-- password=[REDACTED] "));
    assert!(result.text.contains(r#"token="[REDACTED]""#));
    assert!(result.text.contains("<name>Ada</name>"));
    assert!(result.redacted_fields.contains(&"password".to_owned()));
    assert!(result.redacted_fields.contains(&"token".to_owned()));
    assert!(diagnostics
        .iter()
        .all(|diag| !diag.message.contains("SECRET")));

    let mut json_diag = Vec::new();
    let json_comment = r#"<root><!-- {"secret":"COMMENT-JSON-SECRET","user":"a"} --></root>"#;
    let json_result = sanitize_xml_payload(json_comment, "body", &mut json_diag);
    assert!(!json_result.text.contains("COMMENT-JSON-SECRET"));
    assert!(json_result.text.contains("<!--"));
    assert!(json_result.text.contains(r#""user":"a""#));
    assert!(json_result.text.contains("[REDACTED]"));

    let mut doctype_diag = Vec::new();
    let doctype =
        r#"<!DOCTYPE root [<!ENTITY token "DOCTYPE-SECRET">]><root><name>Ada</name></root>"#;
    let doctype_result = sanitize_xml_payload(doctype, "body", &mut doctype_diag);
    assert!(!doctype_result.text.contains("DOCTYPE-SECRET"));
    assert!(!doctype_result.text.contains("<!DOCTYPE"));
    assert!(!doctype_result.text.contains("<!ENTITY"));
    assert!(doctype_result
        .text
        .contains("<root><name>Ada</name></root>"));
    assert!(doctype_result.redacted_fields.contains(&"token".to_owned()));
    assert!(doctype_diag
        .iter()
        .all(|diag| !diag.message.contains("DOCTYPE-SECRET")));
}

#[test]
fn xml_sensitive_outer_elements_redact_cdata_children_and_nested_cdata() {
    let mut diagnostics = Vec::new();
    let raw = r#"<root><password><![CDATA[OUTER-CDATA-SECRET]]></password><name>Ada</name></root>"#;
    let result = sanitize_xml_payload(raw, "body", &mut diagnostics);
    assert!(!result.text.contains("OUTER-CDATA-SECRET"));
    assert!(result.text.contains("<password>[REDACTED]</password>"));
    assert!(result.text.contains("<name>Ada</name>"));

    let child =
        "<root><password><child>OUTER-CHILD-SECRET</child></password><name>Ada</name></root>";
    let child_result = sanitize_xml_payload(child, "body", &mut diagnostics);
    assert!(!child_result.text.contains("OUTER-CHILD-SECRET"));
    assert!(child_result
        .text
        .contains("<password>[REDACTED]</password>"));
    assert!(child_result.text.contains("<name>Ada</name>"));

    let mut nested = String::from("<root>");
    for _ in 0..12 {
        nested.push_str("<![CDATA[");
    }
    nested.push_str("password=DEEP-CDATA-SECRET");
    for _ in 0..12 {
        nested.push_str("]]>");
    }
    nested.push_str("</root>");
    let deeper_diag = &mut diagnostics;
    let deep_result = sanitize_xml_payload(&nested, "body", deeper_diag);
    assert!(!deep_result.text.contains("DEEP-CDATA-SECRET"));
    assert!(deep_result.text.contains("[REDACTED]"));
    assert!(deeper_diag
        .iter()
        .all(|diag| !diag.message.contains("DEEP-CDATA-SECRET")));
}
