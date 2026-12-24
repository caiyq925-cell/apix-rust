//! C1-A..C1-F sentinel regressions exercised through the public adapters, application and cURL
//! export APIs. Secrets must never reach drafts, previews, mapping reports, YAML or exports.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use apix_adapters::compose_with_keychain;
use apix_adapters::import::UnifiedImportParser;
use apix_adapters::keychain::MemoryKeychain;
use apix_core::application::Application;
use apix_core::contract::{ImportMappingReportDto, ImportPlanResponse, RequestExportCurlResponse};
use apix_core::domain::{
    export_request_curl, BodyKind, CurlExport, ImportApplyResult, ImportFormat, ImportInputFile,
    ImportKind, ImportPlanInput, ImportPlanView, KeyValue, MappingCategory, MultipartField,
    MultipartFieldKind, RequestDraft, RequestHooks,
};
use apix_core::ports::ImportParser;
use tempfile::TempDir;

fn parse_input(kind: ImportKind, text: &str) -> ImportPlanInput {
    ImportPlanInput {
        kind,
        display_name: None,
        text: Some(text.to_owned()),
        files: Vec::new(),
    }
}

fn parse_files(kind: ImportKind, files: Vec<(&str, &str)>) -> ImportPlanInput {
    ImportPlanInput {
        kind,
        display_name: None,
        text: None,
        files: files
            .into_iter()
            .map(|(path, content)| ImportInputFile {
                path: path.to_owned(),
                content: content.to_owned(),
            })
            .collect(),
    }
}

fn assert_no_sentinel(haystack: &str, sentinels: &[&str], location: &str) {
    for sentinel in sentinels {
        assert!(
            !haystack.contains(sentinel),
            "sentinel leaked into {location}"
        );
    }
}

fn collect_text_files(root: &Path) -> Vec<(PathBuf, String)> {
    fn walk(base: &Path, dir: &Path, output: &mut Vec<(PathBuf, String)>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|name| name == ".apix") {
                    continue;
                }
                walk(base, &path, output);
            } else if let Ok(text) = fs::read_to_string(&path) {
                output.push((path.strip_prefix(base).unwrap().to_path_buf(), text));
            }
        }
    }
    let mut output = Vec::new();
    walk(root, root, &mut output);
    output
}

fn assert_parsed_absent(parsed: &apix_core::domain::ParsedImport, sentinels: &[&str]) {
    for item in &parsed.items {
        if let Some(draft) = &item.draft {
            let dto: apix_core::contract::RequestDraft = draft.clone().into();
            let json = serde_json::to_string(&dto).unwrap();
            assert_no_sentinel(&json, sentinels, "ParsedImportItem.draft");
        }
        for diagnostic in &item.diagnostics {
            assert_no_sentinel(&diagnostic.message, sentinels, "item diagnostic message");
            assert_no_sentinel(
                &diagnostic.source_path,
                sentinels,
                "item diagnostic sourcePath",
            );
        }
    }
    let report: ImportMappingReportDto = parsed.report.clone().into();
    let report_json = serde_json::to_string(&report).unwrap();
    assert_no_sentinel(&report_json, sentinels, "MappingReport");
}

async fn assert_public_pipeline_absent(
    input: ImportPlanInput,
    sentinels: &[&str],
    collection_name: &str,
    variables: Option<Vec<KeyValue>>,
) -> (ImportPlanView, ImportApplyResult, ImportApplyResultExport) {
    let parsed = UnifiedImportParser
        .parse(&input)
        .expect("source should parse");
    assert_parsed_absent(&parsed, sentinels);
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app: Application =
        compose_with_keychain(root.clone(), Arc::new(MemoryKeychain::new())).unwrap();
    app.workspace_open().await.unwrap();
    let plan = app
        .import_plan_create(input)
        .await
        .expect("plan should create");
    let plan_dto: ImportPlanResponse = plan.clone().into();
    let plan_json = serde_json::to_string(&plan_dto).unwrap();
    assert_no_sentinel(&plan_json, sentinels, "ImportPlanResponse preview");
    let report_dto: ImportMappingReportDto = plan.report.clone().into();
    assert_no_sentinel(
        &serde_json::to_string(&report_dto).unwrap(),
        sentinels,
        "plan mapping report",
    );
    let selected: Vec<String> = plan
        .items
        .iter()
        .filter(|item| item.selected)
        .map(|item| item.item_id.clone())
        .collect();
    assert!(!selected.is_empty());
    let applied = app
        .import_apply(
            &plan.plan_id,
            selected,
            collection_name,
            apix_core::domain::ImportConflictPolicy::Skip,
            variables,
        )
        .await
        .expect("sanitized import should apply");
    let apply_dto: apix_core::contract::ImportApplyResponse = applied.clone().into();
    assert_no_sentinel(
        &serde_json::to_string(&apply_dto).unwrap(),
        sentinels,
        "ImportApplyResponse",
    );
    for (path, text) in collect_text_files(&root) {
        let location = format!("workspace YAML {}", path.display());
        assert_no_sentinel(&text, sentinels, &location);
    }
    let mut first_export = None;
    for created in &applied.created {
        let exported = app
            .request_export_curl(Some(created.request_id.as_str()), None)
            .await
            .expect("created request should export");
        let export_dto: RequestExportCurlResponse = exported.clone().into();
        let export_json = serde_json::to_string(&export_dto).unwrap();
        assert_no_sentinel(&export_json, sentinels, "RequestExportCurlResponse");
        assert_no_sentinel(&exported.curl, sentinels, "CurlExport.curl");
        if first_export.is_none() {
            first_export = Some(exported);
        }
    }
    let exported = first_export.expect("at least one created request");
    (
        plan.clone(),
        applied,
        ImportApplyResultExport { _export: exported },
    )
}

struct ImportApplyResultExport {
    _export: CurlExport,
}

fn base_draft(method: &str, url: &str) -> RequestDraft {
    RequestDraft {
        id: None,
        name: Some("Security Export".into()),
        method: method.into(),
        url: url.into(),
        query: vec![],
        headers: vec![],
        body_kind: BodyKind::None,
        body: String::new(),
        form_fields: vec![],
        path_params: vec![],
        multipart_fields: vec![],
        body_file_name: None,
        graphql_variables: String::new(),
        graphql_operation_name: None,
        variables: vec![],
        hooks: RequestHooks::default(),
        timeout_ms: 30_000,
        base_revision: None,
        auth_mode: None,
        auth_ref: None,
        network: None,
    }
}

#[tokio::test]
async fn c1a_common_api_key_headers_are_never_persisted() {
    let sentinels = [
        "C1A-GOOG-SECRET",
        "C1A-APIM-SECRET",
        "C1A-SUB-SECRET",
        "C1A-AUTH-SECRET",
        "C1A-FUNC-SECRET",
        "C1A-APIKEY-SECRET",
        "C1A-UNDERSCORE-SECRET",
        "C1A-XTOKEN-SECRET",
    ];
    let command = format!(
        "curl 'https://example.test/headers' -H 'X-Goog-Api-Key: {}' -H 'Ocp-Apim-Subscription-Key: {}' -H 'X-Subscription-Key: {}' -H 'X-Auth-Key: {}' -H 'X-Functions-Key: {}' -H 'Api-Key: {}' -H 'Api_Key: {}' -H 'X-Api-Token: {}' -H 'Accept: application/json' -H 'X-Request-ID: REQ-123'",
        sentinels[0], sentinels[1], sentinels[2], sentinels[3], sentinels[4], sentinels[5], sentinels[6], sentinels[7]
    );
    let parsed = UnifiedImportParser
        .parse(&parse_input(ImportKind::Curl, &command))
        .unwrap();
    let draft = parsed.items[0].draft.as_ref().unwrap();
    assert!(draft
        .headers
        .iter()
        .any(|row| row.key == "Accept" && row.value == "application/json"));
    assert!(draft
        .headers
        .iter()
        .any(|row| row.key == "X-Request-ID" && row.value == "REQ-123"));
    assert_eq!(draft.headers.len(), 2);
    assert!(
        parsed.items[0]
            .diagnostics
            .iter()
            .filter(|diag| diag.category == MappingCategory::UnrecognizedAuth)
            .count()
            >= 8
    );
    let (plan, applied, _) = assert_public_pipeline_absent(
        parse_input(ImportKind::Curl, &command),
        &sentinels,
        "C1A Headers",
        None,
    )
    .await;
    assert_eq!(plan.items.len(), 1);
    assert_eq!(applied.created.len(), 1);
}

#[tokio::test]
async fn c1b_c1c_openapi_server_and_literal_parameters_are_redacted() {
    let json = r#"{
      "openapi": "3.0.0",
      "info": {"title": "C1 OpenAPI"},
      "servers": [{"url": "https://user:pass@example.test/api?token=C1B-SERVER-SECRET&q=1", "variables": {"apiKey": {"default": "C1B-SERVER-VAR-SECRET"}}}],
      "paths": {
        "/items/{token}": {
          "get": {
            "summary": "C1 Get",
            "parameters": [
              {"name": "token", "in": "path", "required": true, "schema": {"type": "string", "example": "C1C-PATH-SECRET"}},
              {"name": "token", "in": "query", "schema": {"type": "string", "example": "C1C-QUERY-SECRET"}},
              {"name": "api_key", "in": "query", "schema": {"type": "string", "example": "C1C-APIKEY-SECRET"}},
              {"name": "X-Goog-Api-Key", "in": "header", "schema": {"type": "string", "example": "C1C-HEADER-SECRET"}},
              {"name": "X-Request-ID", "in": "header", "schema": {"type": "string", "example": "C1C-TRACE-OK"}}
            ],
            "responses": {"200": {"description": "ok"}}
          }
        }
      }
    }"#;
    let sentinels = [
        "C1B-SERVER-SECRET",
        "C1B-SERVER-VAR-SECRET",
        "C1C-PATH-SECRET",
        "C1C-QUERY-SECRET",
        "C1C-APIKEY-SECRET",
        "C1C-HEADER-SECRET",
    ];
    let parsed = UnifiedImportParser
        .parse(&parse_input(ImportKind::Openapi, json))
        .unwrap();
    let base = parsed
        .collection_variables
        .iter()
        .find(|row| row.key == "baseUrl")
        .unwrap();
    assert_eq!(base.value, "https://example.test/api?token=[REDACTED]&q=1");
    assert!(!base.value.contains("user"));
    let draft = parsed.items[0].draft.as_ref().unwrap();
    assert!(draft
        .query
        .iter()
        .filter(|row| row.key == "token")
        .all(|row| row.value == "[REDACTED]"));
    assert!(draft
        .path_params
        .iter()
        .any(|row| row.key == "token" && row.value == "[REDACTED]"));
    assert!(draft
        .headers
        .iter()
        .any(|row| row.key == "X-Request-ID" && row.value == "C1C-TRACE-OK"));
    assert!(!draft.headers.iter().any(|row| row.key == "X-Goog-Api-Key"));
    assert_parsed_absent(&parsed, &sentinels);
    let (plan, applied, _) = assert_public_pipeline_absent(
        parse_input(ImportKind::Openapi, json),
        &sentinels,
        "C1B OpenAPI",
        None,
    )
    .await;
    assert_eq!(plan.items.len(), 1);
    assert_eq!(applied.created.len(), 1);

    let used_var = r#"{
      "openapi": "3.0.0",
      "info": {"title": "C1 OpenAPI Server Variable"},
      "servers": [{"url": "https://example.test/api?apiKey={apiKey}", "variables": {"apiKey": {"default": "C1B-USED-VAR-SECRET"}}}],
      "paths": {"/x": {"get": {"responses": {"200": {"description": "ok"}}}}}
    }"#;
    let parsed = UnifiedImportParser
        .parse(&parse_input(ImportKind::Openapi, used_var))
        .unwrap();
    let base = parsed
        .collection_variables
        .iter()
        .find(|row| row.key == "baseUrl")
        .unwrap();
    assert_eq!(base.value, "https://example.test/api?apiKey=[REDACTED]");
    assert!(parsed.report.entries.iter().any(|entry| {
        entry.category == MappingCategory::UnrecognizedAuth
            && entry.source_path == "servers[0].variables.apiKey"
    }));
    let (plan, applied, _) = assert_public_pipeline_absent(
        parse_input(ImportKind::Openapi, used_var),
        &["C1B-USED-VAR-SECRET"],
        "C1B OpenAPI Used Var",
        None,
    )
    .await;
    assert_eq!(plan.items.len(), 1);
    assert_eq!(applied.created.len(), 1);
}

#[tokio::test]
async fn c1e_openapi_request_bodies_are_redacted() {
    let document = serde_json::json!({
        "openapi": "3.0.0",
        "info": {"title": "C1 OpenAPI Bodies"},
        "servers": [{"url": "https://example.test"}],
        "paths": {
            "/json": {"post": {"requestBody": {"content": {"application/json": {"example": {"password": "C1E-OA-JSON-SECRET", "user": "a"}}}}, "responses": {}}},
            "/json-invalid": {"post": {"requestBody": {"content": {"application/json": {"example": "{\"password\":\"C1E-OA-INVALID-SECRET\""}}}, "responses": {}}},
            "/xml": {"post": {"requestBody": {"content": {"application/xml": {"example": "<root><password>C1E-OA-XML-SECRET</password><name>Ada</name></root>"}}}, "responses": {}}},
            "/text": {"post": {"requestBody": {"content": {"text/plain": {"example": "password=C1E-OA-TEXT-SECRET&user=a"}}}, "responses": {}}},
            "/form": {"post": {"requestBody": {"content": {"application/x-www-form-urlencoded": {"example": {"password": "C1E-OA-FORM-SECRET", "user": "a"}}}}, "responses": {}}},
            "/multipart": {"post": {"requestBody": {"content": {"multipart/form-data": {"example": {"password": "C1E-OA-MULTI-SECRET", "note": "hello"}}}}, "responses": {}}},
            "/fallback": {"post": {"requestBody": {"content": {"application/octet-stream": {"example": "token=C1E-OA-FALLBACK-SECRET&user=a"}}}, "responses": {}}}
        }
    });
    let raw = serde_json::to_string(&document).unwrap();
    let sentinels = [
        "C1E-OA-JSON-SECRET",
        "C1E-OA-INVALID-SECRET",
        "C1E-OA-XML-SECRET",
        "C1E-OA-TEXT-SECRET",
        "C1E-OA-FORM-SECRET",
        "C1E-OA-MULTI-SECRET",
        "C1E-OA-FALLBACK-SECRET",
    ];
    let parsed = UnifiedImportParser
        .parse(&parse_input(ImportKind::Openapi, &raw))
        .unwrap();
    assert_eq!(parsed.items.len(), 7);
    assert_parsed_absent(&parsed, &sentinels);
    let (plan, applied, _) = assert_public_pipeline_absent(
        parse_input(ImportKind::Openapi, &raw),
        &sentinels,
        "C1E OpenAPI Bodies",
        None,
    )
    .await;
    assert_eq!(plan.items.len(), 7);
    assert_eq!(applied.created.len(), 7);
}

#[tokio::test]
async fn c1d_graphql_variables_are_redacted_or_cleared_in_postman_sources() {
    let v21 = r#"{
      "info": {"name": "C1 GraphQL v21", "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
      "item": [
        {"name": "GQL valid", "request": {"method": "POST", "url": "https://example.test/graphql", "body": {"mode": "graphql", "graphql": {"query": "query { viewer { id } }", "variables": "{\"password\":\"C1D-V21-SECRET\",\"input\":{\"token\":\"C1D-V21-NESTED\"},\"name\":\"a\"}"}}}},
        {"name": "GQL invalid", "request": {"method": "POST", "url": "https://example.test/graphql2", "body": {"mode": "graphql", "graphql": {"query": "query { viewer { id } }", "variables": "{\"password\":\"C1D-V21-INVALID-SECRET\""}}}},
        {"name": "Raw invalid JSON", "request": {"method": "POST", "url": "https://example.test/raw", "body": {"mode": "raw", "raw": "{\"password\":\"C1E-V21-RAW-SECRET\"", "options": {"raw": {"language": "json"}}}}},
        {"name": "Raw XML", "request": {"method": "POST", "url": "https://example.test/xml", "body": {"mode": "raw", "raw": "<root><token>C1E-V21-XML-SECRET</token><name>Ada</name></root>", "options": {"raw": {"language": "xml"}}}}}
      ]
    }"#;
    let sentinels = [
        "C1D-V21-SECRET",
        "C1D-V21-NESTED",
        "C1D-V21-INVALID-SECRET",
        "C1E-V21-RAW-SECRET",
        "C1E-V21-XML-SECRET",
    ];
    let parsed = UnifiedImportParser
        .parse(&parse_input(ImportKind::PostmanV21, v21))
        .unwrap();
    let valid = parsed.items[0].draft.as_ref().unwrap();
    assert_eq!(valid.body_kind, BodyKind::Graphql);
    assert!(valid.graphql_variables.contains("[REDACTED]"));
    assert!(valid.graphql_variables.contains("\"name\":\"a\""));
    let invalid = parsed.items[1].draft.as_ref().unwrap();
    assert_eq!(invalid.graphql_variables, "{}");
    assert_eq!(
        parsed.items[2].draft.as_ref().unwrap().body_kind,
        BodyKind::Raw
    );
    assert!(parsed.items[3]
        .draft
        .as_ref()
        .unwrap()
        .body
        .contains("<name>Ada</name>"));
    assert_parsed_absent(&parsed, &sentinels);
    let (plan, applied, _) = assert_public_pipeline_absent(
        parse_input(ImportKind::PostmanV21, v21),
        &sentinels,
        "C1D Postman v21",
        None,
    )
    .await;
    assert_eq!(plan.items.len(), 4);
    assert_eq!(applied.created.len(), 4);

    let v3_files = vec![
        (".resources/definition.yaml", "$kind: collection\nname: C1 GraphQL v3\n"),
        (
            "gql.request.yaml",
            "$kind: http-request\nname: GQL\nurl: https://example.test/graphql\nmethod: POST\nbody:\n  type: graphql\n  graphql:\n    query: 'query { viewer { id } }'\n    variables:\n      token: C1D-V3-SECRET\n      name: a\n",
        ),
        (
            "raw-json.request.yaml",
            "$kind: http-request\nname: Raw JSON\nurl: https://example.test/raw\nmethod: POST\nbody:\n  type: json\n  content: '{\"token\":\"C1E-V3-JSON-SECRET\"'\n",
        ),
        (
            "raw-xml.request.yaml",
            "$kind: http-request\nname: XML\nurl: https://example.test/xml\nmethod: POST\nbody:\n  type: xml\n  content: '<root><password>C1E-V3-XML-SECRET</password><name>Ada</name></root>'\n",
        ),
        (
            "raw-fallback.request.yaml",
            "$kind: http-request\nname: Raw fallback\nurl: https://example.test/raw2\nmethod: POST\nbody:\n  type: text\n  content: '<root><token>C1E-V3-FALLBACK-SECRET</token></root>'\n",
        ),
    ];
    let v3_sentinels = [
        "C1D-V3-SECRET",
        "C1E-V3-JSON-SECRET",
        "C1E-V3-XML-SECRET",
        "C1E-V3-FALLBACK-SECRET",
    ];
    let parsed = UnifiedImportParser
        .parse(&parse_files(ImportKind::PostmanV3, v3_files.clone()))
        .unwrap();
    assert_parsed_absent(&parsed, &v3_sentinels);
    let (plan, applied, _) = assert_public_pipeline_absent(
        parse_files(ImportKind::PostmanV3, v3_files),
        &v3_sentinels,
        "C1D Postman v3",
        None,
    )
    .await;
    assert_eq!(plan.items.len(), 4);
    assert_eq!(applied.created.len(), 4);
}

#[tokio::test]
async fn c1e_curl_har_invalid_json_and_raw_fallbacks_are_redacted() {
    let sentinels = [
        "C1E-CURL-JSON-SECRET",
        "C1E-CURL-FORM-SECRET",
        "C1E-CURL-XML-SECRET",
        "C1E-HAR-FORM-SECRET",
        "C1E-HAR-JSON-SECRET",
        "C1E-HAR-XML-SECRET",
    ];
    let curl_invalid_json = "curl -X POST 'https://example.test/json' -H 'Content-Type: application/json' --data-raw '{\"password\":\"C1E-CURL-JSON-SECRET\"'";
    let parsed = UnifiedImportParser
        .parse(&parse_input(ImportKind::Curl, curl_invalid_json))
        .unwrap();
    assert_eq!(
        parsed.items[0].draft.as_ref().unwrap().body_kind,
        BodyKind::Raw
    );
    assert_parsed_absent(&parsed, &sentinels);
    assert_public_pipeline_absent(
        parse_input(ImportKind::Curl, curl_invalid_json),
        &sentinels,
        "C1E cURL JSON",
        None,
    )
    .await;

    let curl_form = "curl -X POST 'https://example.test/form' --data-raw 'password=C1E-CURL-FORM-SECRET&user=a'";
    let parsed = UnifiedImportParser
        .parse(&parse_input(ImportKind::Curl, curl_form))
        .unwrap();
    let draft = parsed.items[0].draft.as_ref().unwrap();
    assert_eq!(draft.body_kind, BodyKind::FormUrlEncoded);
    assert!(draft
        .form_fields
        .iter()
        .any(|row| row.key == "user" && row.value == "a"));
    assert_parsed_absent(&parsed, &sentinels);
    assert_public_pipeline_absent(
        parse_input(ImportKind::Curl, curl_form),
        &sentinels,
        "C1E cURL form",
        None,
    )
    .await;

    let curl_xml = "curl -X POST 'https://example.test/xml' -H 'Content-Type: application/xml' -d '<root><password>C1E-CURL-XML-SECRET</password><name>Ada</name></root>'";
    let parsed = UnifiedImportParser
        .parse(&parse_input(ImportKind::Curl, curl_xml))
        .unwrap();
    let draft = parsed.items[0].draft.as_ref().unwrap();
    assert_eq!(draft.body_kind, BodyKind::Xml);
    assert!(draft.body.contains("<name>Ada</name>"));
    assert_parsed_absent(&parsed, &sentinels);
    assert_public_pipeline_absent(
        parse_input(ImportKind::Curl, curl_xml),
        &sentinels,
        "C1E cURL XML",
        None,
    )
    .await;

    let har = r#"{
      "log": {"version": "1.2", "entries": [
        {"request": {"method": "POST", "url": "https://example.test/form", "postData": {"text": "password=C1E-HAR-FORM-SECRET&user=a"}}},
        {"request": {"method": "POST", "url": "https://example.test/json", "postData": {"mimeType": "application/json", "text": "{\"password\":\"C1E-HAR-JSON-SECRET\""}}},
        {"request": {"method": "POST", "url": "https://example.test/xml", "postData": {"mimeType": "application/xml", "text": "<root><token>C1E-HAR-XML-SECRET</token><name>Ada</name></root>"}}}
      ]}
    }"#;
    let parsed = UnifiedImportParser
        .parse(&parse_input(ImportKind::Har, har))
        .unwrap();
    assert_eq!(parsed.items.len(), 3);
    assert_parsed_absent(&parsed, &sentinels);
    let (plan, applied, _) = assert_public_pipeline_absent(
        parse_input(ImportKind::Har, har),
        &sentinels,
        "C1E HAR",
        None,
    )
    .await;
    assert_eq!(plan.items.len(), 3);
    assert_eq!(applied.created.len(), 3);
}

#[tokio::test]
async fn c1f_curl_export_redacts_all_body_shapes_without_mutating_draft() {
    let sentinels = [
        "C1F-JSON-SECRET",
        "C1F-RAW-SECRET",
        "C1F-XML-SECRET",
        "C1F-GQL-SECRET",
        "C1F-FORM-SECRET",
        "C1F-MULTIPART-SECRET",
        "C1F-QUERY-SECRET",
        "C1F-HEADER-SECRET",
    ];
    let mut draft = base_draft("POST", "https://example.test/export");
    draft.query = vec![
        KeyValue::enabled("token", "C1F-QUERY-SECRET"),
        KeyValue::enabled("q", "safe"),
        KeyValue::enabled("placeholder", "{{token}}"),
    ];
    draft.headers = vec![
        KeyValue::enabled("X-Goog-Api-Key", "C1F-HEADER-SECRET"),
        KeyValue::enabled("Accept", "application/json"),
    ];
    draft.body_kind = BodyKind::Json;
    draft.body = r#"{"password":"C1F-JSON-SECRET","user":"a","token":"{{token}}"}"#.into();
    let json_export = export_request_curl(&draft).unwrap();
    assert_no_sentinel(&json_export.curl, &sentinels, "JSON export curl");
    let json_export_dto: RequestExportCurlResponse = json_export.clone().into();
    assert_no_sentinel(
        &serde_json::to_string(&json_export_dto).unwrap(),
        &sentinels,
        "JSON export result",
    );
    assert!(json_export.curl.contains(r#"{"password":"[REDACTED]""#));
    assert!(json_export.curl.contains(r#""user":"a""#));
    assert!(json_export.curl.contains("{{token}}"));
    assert!(json_export
        .redacted_fields
        .iter()
        .any(|field| field == "body.password"));
    assert!(json_export
        .redacted_fields
        .iter()
        .any(|field| field == "headers.X-Goog-Api-Key"));
    assert!(json_export
        .redacted_fields
        .iter()
        .any(|field| field == "url.query.token"));
    assert!(
        draft.body.contains("C1F-JSON-SECRET"),
        "draft must not be mutated"
    );
    let body_copy = draft.body.clone();

    draft.body_kind = BodyKind::Raw;
    draft.body = r#"{"token":"C1F-RAW-SECRET","user":"a"}"#.into();
    let raw_export = export_request_curl(&draft).unwrap();
    assert_no_sentinel(&raw_export.curl, &sentinels, "raw export curl");
    assert!(raw_export.curl.contains("[REDACTED]"));
    assert!(raw_export
        .redacted_fields
        .iter()
        .any(|field| field.starts_with("body.")));

    draft.body_kind = BodyKind::Xml;
    draft.body = "<root><password>C1F-XML-SECRET</password><name>Ada</name></root>".into();
    let xml_export = export_request_curl(&draft).unwrap();
    assert_no_sentinel(&xml_export.curl, &sentinels, "XML export curl");
    assert!(xml_export.curl.contains("<password>[REDACTED]</password>"));
    assert!(xml_export.curl.contains("<name>Ada</name>"));

    draft.body_kind = BodyKind::Graphql;
    draft.body = "query { viewer { id } }".into();
    draft.graphql_variables = r#"{"token":"C1F-GQL-SECRET","name":"a"}"#.into();
    let gql_export = export_request_curl(&draft).unwrap();
    assert_no_sentinel(&gql_export.curl, &sentinels, "GraphQL export curl");
    assert!(gql_export.curl.contains("[REDACTED]"));
    assert!(gql_export.curl.contains(r#""name":"a""#));
    assert!(gql_export
        .redacted_fields
        .iter()
        .any(|field| field == "graphqlVariables.token"));

    draft.body_kind = BodyKind::FormUrlEncoded;
    draft.body = String::new();
    draft.form_fields = vec![
        KeyValue::enabled("password", "C1F-FORM-SECRET"),
        KeyValue::enabled("user", "a"),
        KeyValue::enabled("token", "{{token}}"),
    ];
    let form_export = export_request_curl(&draft).unwrap();
    assert_no_sentinel(&form_export.curl, &sentinels, "form export curl");
    assert!(form_export.curl.contains("password=[REDACTED]"));
    assert!(form_export.curl.contains("user=a"));
    assert!(form_export.curl.contains("token={{token}}"));
    assert!(form_export
        .redacted_fields
        .iter()
        .any(|field| field == "formFields.password"));

    draft.body_kind = BodyKind::FormData;
    draft.multipart_fields = vec![
        MultipartField {
            key: "password".into(),
            kind: MultipartFieldKind::Text,
            value: "C1F-MULTIPART-SECRET".into(),
            file_name: None,
            content_type: None,
            enabled: true,
        },
        MultipartField {
            key: "note".into(),
            kind: MultipartFieldKind::Text,
            value: "hello".into(),
            file_name: None,
            content_type: None,
            enabled: true,
        },
    ];
    let multipart_export = export_request_curl(&draft).unwrap();
    assert_no_sentinel(&multipart_export.curl, &sentinels, "multipart export curl");
    assert!(multipart_export.curl.contains("password=[REDACTED]"));
    assert!(multipart_export.curl.contains("note=hello"));
    assert!(multipart_export
        .redacted_fields
        .iter()
        .any(|field| field == "multipartFields.password"));

    // Application export of a saved request also sanitizes while the saved draft stays intact.
    let temp = TempDir::new().unwrap();
    let app: Application = compose_with_keychain(
        temp.path().join("workspace"),
        Arc::new(MemoryKeychain::new()),
    )
    .unwrap();
    app.workspace_open().await.unwrap();
    draft.body_kind = BodyKind::Json;
    draft.body = body_copy;
    draft.graphql_variables = String::new();
    draft.form_fields.clear();
    draft.multipart_fields.clear();
    let mut save_draft = draft.clone();
    save_draft.name = None;
    save_draft.base_revision = None;
    save_draft.variables = vec![KeyValue::enabled("token", "safe-token")];
    let saved = app.request_save(save_draft).await.unwrap();
    let saved_export = app
        .request_export_curl(Some(saved.id.as_str()), None)
        .await
        .unwrap();
    let dto: RequestExportCurlResponse = saved_export.clone().into();
    assert_no_sentinel(
        &serde_json::to_string(&dto).unwrap(),
        &sentinels,
        "saved request export response",
    );
    assert_no_sentinel(&saved_export.curl, &sentinels, "saved request export curl");
    assert!(saved_export.curl.contains("[REDACTED]"));
}

#[tokio::test]
async fn c1_error_messages_do_not_echo_secret_sentinels() {
    let bad_curl = "curl 'https://example.test/?token=C1ERR-CURL-SECRET' -H 'unterminated";
    let error = UnifiedImportParser
        .parse(&parse_input(ImportKind::Curl, bad_curl))
        .unwrap_err();
    assert_no_sentinel(
        &format!("{:?}", error),
        &["C1ERR-CURL-SECRET"],
        "cURL import error",
    );
    let external = r#"{"openapi":"3.0.0","info":{"title":"C1 Error"},"paths":{"/a":{"get":{"parameters":[{"$ref":"https://example.test/C1ERR-REF-SECRET"}],"responses":{}}}}}"#;
    let error = UnifiedImportParser
        .parse(&parse_input(ImportKind::Openapi, external))
        .unwrap_err();
    assert_eq!(
        error.code,
        apix_core::domain::error_codes::IMPORT_UNSUPPORTED
    );
    assert_no_sentinel(
        &format!("{:?}", error),
        &["C1ERR-REF-SECRET"],
        "OpenAPI import error",
    );
    let _ = ImportFormat::Curl;
}

#[tokio::test]
async fn r2_xml_opaque_segments_are_redacted_across_public_importers() {
    let sentinels = [
        "C1E-R2-CURL-CDATA-FORM",
        "C1E-R2-CURL-CDATA-JSON",
        "C1E-R2-CURL-COMMENT",
        "C1E-R2-CURL-PI",
        "C1E-R2-CURL-ENTITY",
        "C1E-R2-CURL-OUTER",
        "C1E-R2-HAR-CDATA",
        "C1E-R2-HAR-COMMENT",
        "C1E-R2-HAR-PI",
        "C1E-R2-HAR-JSON",
        "C1E-R2-V21-CDATA",
        "C1E-R2-V21-COMMENT",
        "C1E-R2-V21-PI",
        "C1E-R2-V21-OUTER",
        "C1E-R2-V3-CDATA",
        "C1E-R2-V3-COMMENT",
        "C1E-R2-V3-PI",
        "C1E-R2-V3-OUTER",
        "C1E-R2-OA-CDATA",
        "C1E-R2-OA-JSON",
        "C1E-R2-OA-COMMENT",
        "C1E-R2-OA-PI",
        "C1E-R2-OA-OUTER",
    ];

    let curl_form = r#"curl -X POST 'https://example.test/r2-cdata-form' -H 'Content-Type: application/xml' --data-raw '<root><![CDATA[password=C1E-R2-CURL-CDATA-FORM&user=a]]></root>'"#;
    let parsed = UnifiedImportParser
        .parse(&parse_input(ImportKind::Curl, curl_form))
        .unwrap();
    let draft = parsed.items[0].draft.as_ref().unwrap();
    assert_eq!(draft.body_kind, BodyKind::Xml);
    assert!(draft
        .body
        .contains("<![CDATA[password=[REDACTED]&user=a]]>"));
    assert_parsed_absent(&parsed, &sentinels);
    let (plan, applied, _) = assert_public_pipeline_absent(
        parse_input(ImportKind::Curl, curl_form),
        &sentinels,
        "R2 cURL CDATA Form",
        None,
    )
    .await;
    assert_eq!(plan.items.len(), 1);
    assert_eq!(applied.created.len(), 1);

    let curl_json = r#"curl -X POST 'https://example.test/r2-cdata-json' -H 'Content-Type: application/xml' --data-raw '<root><![CDATA[{"token":"C1E-R2-CURL-CDATA-JSON","name":"Ada"}]]></root>'"#;
    let parsed = UnifiedImportParser
        .parse(&parse_input(ImportKind::Curl, curl_json))
        .unwrap();
    let draft = parsed.items[0].draft.as_ref().unwrap();
    assert_eq!(draft.body_kind, BodyKind::Xml);
    assert!(draft.body.contains("<![CDATA["));
    assert!(draft.body.contains(r#""name":"Ada""#));
    assert!(draft.body.contains("[REDACTED]"));
    assert_parsed_absent(&parsed, &sentinels);
    let (plan, applied, _) = assert_public_pipeline_absent(
        parse_input(ImportKind::Curl, curl_json),
        &sentinels,
        "R2 cURL CDATA JSON",
        None,
    )
    .await;
    assert_eq!(plan.items.len(), 1);
    assert_eq!(applied.created.len(), 1);

    let curl_opaque = r#"curl -X POST 'https://example.test/r2-opaque' -H 'Content-Type: application/xml' --data-raw '<root><!-- password=C1E-R2-CURL-COMMENT --><?note token="C1E-R2-CURL-PI"?><!DOCTYPE root [<!ENTITY token "C1E-R2-CURL-ENTITY">]><name>Ada</name></root>'"#;
    let parsed = UnifiedImportParser
        .parse(&parse_input(ImportKind::Curl, curl_opaque))
        .unwrap();
    let draft = parsed.items[0].draft.as_ref().unwrap();
    assert!(draft.body.contains("password=[REDACTED]"));
    assert!(draft.body.contains(r#"token="[REDACTED]""#));
    assert!(draft.body.contains("<name>Ada</name>"));
    assert!(!draft.body.contains("<!DOCTYPE"));
    assert!(!draft.body.contains("<!ENTITY"));
    assert_parsed_absent(&parsed, &sentinels);
    let (plan, applied, _) = assert_public_pipeline_absent(
        parse_input(ImportKind::Curl, curl_opaque),
        &sentinels,
        "R2 cURL Opaque",
        None,
    )
    .await;
    assert_eq!(plan.items.len(), 1);
    assert_eq!(applied.created.len(), 1);

    let curl_outer = r#"curl -X POST 'https://example.test/r2-outer' -H 'Content-Type: application/xml' --data-raw '<root><password><![CDATA[C1E-R2-CURL-OUTER]]></password><name>Ada</name></root>'"#;
    let parsed = UnifiedImportParser
        .parse(&parse_input(ImportKind::Curl, curl_outer))
        .unwrap();
    let draft = parsed.items[0].draft.as_ref().unwrap();
    assert!(draft.body.contains("<password>[REDACTED]</password>"));
    assert!(draft.body.contains("<name>Ada</name>"));
    assert_parsed_absent(&parsed, &sentinels);
    let (plan, applied, _) = assert_public_pipeline_absent(
        parse_input(ImportKind::Curl, curl_outer),
        &sentinels,
        "R2 cURL Outer",
        None,
    )
    .await;
    assert_eq!(plan.items.len(), 1);
    assert_eq!(applied.created.len(), 1);

    let curl_ordinary = r#"curl -X POST 'https://example.test/r2-ordinary' -H 'Content-Type: application/xml' --data-raw '<?xml version="1.0"?><note><!-- ordinary note --><![CDATA[user=a]]></note>'"#;
    let parsed = UnifiedImportParser
        .parse(&parse_input(ImportKind::Curl, curl_ordinary))
        .unwrap();
    let draft = parsed.items[0].draft.as_ref().unwrap();
    assert_eq!(
        draft.body,
        r#"<?xml version="1.0"?><note><!-- ordinary note --><![CDATA[user=a]]></note>"#
    );

    let har = serde_json::json!({
        "log": {"version": "1.2", "entries": [
            {"request": {"method": "POST", "url": "https://example.test/r2-har-cdata", "postData": {"mimeType": "application/xml", "text": "<root><![CDATA[password=C1E-R2-HAR-CDATA&user=a]]></root>"}}},
            {"request": {"method": "POST", "url": "https://example.test/r2-har-opaque", "postData": {"mimeType": "application/xml", "text": "<root><!-- password=C1E-R2-HAR-COMMENT --><?note token=\"C1E-R2-HAR-PI\"?><name>Ada</name></root>"}}},
            {"request": {"method": "POST", "url": "https://example.test/r2-har-json", "postData": {"mimeType": "application/xml", "text": "<root><![CDATA[{\"token\":\"C1E-R2-HAR-JSON\",\"name\":\"Ada\"}]]></root>"}}}
        ]}
    })
    .to_string();
    let parsed = UnifiedImportParser
        .parse(&parse_input(ImportKind::Har, &har))
        .unwrap();
    assert_eq!(parsed.items.len(), 3);
    assert_parsed_absent(&parsed, &sentinels);
    let (plan, applied, _) = assert_public_pipeline_absent(
        parse_input(ImportKind::Har, &har),
        &sentinels,
        "R2 HAR XML",
        None,
    )
    .await;
    assert_eq!(plan.items.len(), 3);
    assert_eq!(applied.created.len(), 3);

    let v21 = serde_json::json!({
        "info": {"name": "R2 v21", "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
        "item": [
            {"name": "CDATA form", "request": {"method": "POST", "url": "https://example.test/r2-v21-cdata", "body": {"mode": "raw", "raw": "<root><![CDATA[password=C1E-R2-V21-CDATA&user=a]]></root>", "options": {"raw": {"language": "xml"}}}}},
            {"name": "Opaque", "request": {"method": "POST", "url": "https://example.test/r2-v21-opaque", "body": {"mode": "raw", "raw": "<root><!-- token=C1E-R2-V21-COMMENT --><?note token=\"C1E-R2-V21-PI\"?><name>Ada</name></root>", "options": {"raw": {"language": "xml"}}}}},
            {"name": "Outer", "request": {"method": "POST", "url": "https://example.test/r2-v21-outer", "body": {"mode": "raw", "raw": "<root><password><![CDATA[C1E-R2-V21-OUTER]]></password><name>Ada</name></root>", "options": {"raw": {"language": "xml"}}}}}
        ]
    })
    .to_string();
    let parsed = UnifiedImportParser
        .parse(&parse_input(ImportKind::PostmanV21, &v21))
        .unwrap();
    assert_eq!(parsed.items.len(), 3);
    assert_parsed_absent(&parsed, &sentinels);
    let (plan, applied, _) = assert_public_pipeline_absent(
        parse_input(ImportKind::PostmanV21, &v21),
        &sentinels,
        "R2 Postman v21 XML",
        None,
    )
    .await;
    assert_eq!(plan.items.len(), 3);
    assert_eq!(applied.created.len(), 3);

    let v3_files = vec![
        (".resources/definition.yaml", "$kind: collection\nname: R2 v3 XML\n"),
        (
            "cdata.request.yaml",
            "$kind: http-request\nname: CDATA\nurl: https://example.test/r2-v3-cdata\nmethod: POST\nbody:\n  type: xml\n  content: |-\n    <root><![CDATA[password=C1E-R2-V3-CDATA&user=a]]></root>\n",
        ),
        (
            "opaque.request.yaml",
            "$kind: http-request\nname: Opaque\nurl: https://example.test/r2-v3-opaque\nmethod: POST\nbody:\n  type: xml\n  content: |-\n    <root><!-- password=C1E-R2-V3-COMMENT --><?note token=\"C1E-R2-V3-PI\"?><name>Ada</name></root>\n",
        ),
        (
            "outer.request.yaml",
            "$kind: http-request\nname: Outer\nurl: https://example.test/r2-v3-outer\nmethod: POST\nbody:\n  type: xml\n  content: |-\n    <root><password><![CDATA[C1E-R2-V3-OUTER]]></password><name>Ada</name></root>\n",
        ),
    ];
    let parsed = UnifiedImportParser
        .parse(&parse_files(ImportKind::PostmanV3, v3_files.clone()))
        .unwrap();
    assert_eq!(parsed.items.len(), 3);
    assert_parsed_absent(&parsed, &sentinels);
    let (plan, applied, _) = assert_public_pipeline_absent(
        parse_files(ImportKind::PostmanV3, v3_files),
        &sentinels,
        "R2 Postman v3 XML",
        None,
    )
    .await;
    assert_eq!(plan.items.len(), 3);
    assert_eq!(applied.created.len(), 3);

    let openapi = serde_json::json!({
        "openapi": "3.0.0",
        "info": {"title": "R2 OpenAPI XML"},
        "servers": [{"url": "https://example.test"}],
        "paths": {
            "/cdata": {"post": {"requestBody": {"content": {"application/xml": {"example": "<root><![CDATA[password=C1E-R2-OA-CDATA&user=a]]></root>"}}}, "responses": {}}},
            "/json-cdata": {"post": {"requestBody": {"content": {"application/xml": {"example": "<root><![CDATA[{\"token\":\"C1E-R2-OA-JSON\",\"name\":\"Ada\"}]]></root>"}}}, "responses": {}}},
            "/opaque": {"post": {"requestBody": {"content": {"application/xml": {"example": "<root><!-- password=C1E-R2-OA-COMMENT --><?note token=\"C1E-R2-OA-PI\"?><name>Ada</name></root>"}}}, "responses": {}}},
            "/outer": {"post": {"requestBody": {"content": {"application/xml": {"example": "<root><password><![CDATA[C1E-R2-OA-OUTER]]></password><name>Ada</name></root>"}}}, "responses": {}}}
        }
    })
    .to_string();
    let parsed = UnifiedImportParser
        .parse(&parse_input(ImportKind::Openapi, &openapi))
        .unwrap();
    assert_eq!(parsed.items.len(), 4);
    assert_parsed_absent(&parsed, &sentinels);
    let (plan, applied, _) = assert_public_pipeline_absent(
        parse_input(ImportKind::Openapi, &openapi),
        &sentinels,
        "R2 OpenAPI XML",
        None,
    )
    .await;
    assert_eq!(plan.items.len(), 4);
    assert_eq!(applied.created.len(), 4);
}

#[tokio::test]
async fn r2_xml_opaque_export_redacts_draft_and_saved_request_without_mutation() {
    let sentinels = [
        "C1E-R2-EXPORT-CDATA",
        "C1E-R2-EXPORT-COMMENT",
        "C1E-R2-EXPORT-PI",
    ];
    let body = r#"<root><![CDATA[password=C1E-R2-EXPORT-CDATA&user=a]]><!-- token=C1E-R2-EXPORT-COMMENT --><?note token="C1E-R2-EXPORT-PI"?><name>Ada</name></root>"#.to_owned();
    let mut draft = base_draft("POST", "https://example.test/r2-export");
    draft.body_kind = BodyKind::Xml;
    draft.body = body.clone();
    let exported = export_request_curl(&draft).unwrap();
    assert_no_sentinel(&exported.curl, &sentinels, "XML opaque draft export curl");
    let dto: RequestExportCurlResponse = exported.clone().into();
    assert_no_sentinel(
        &serde_json::to_string(&dto).unwrap(),
        &sentinels,
        "XML opaque draft export DTO",
    );
    assert!(exported.curl.contains("password=[REDACTED]"));
    assert!(exported.curl.contains(r#"token="[REDACTED]""#));
    assert!(exported.curl.contains("<name>Ada</name>"));
    assert!(exported
        .redacted_fields
        .iter()
        .any(|field| field == "body.password"));
    assert!(exported
        .redacted_fields
        .iter()
        .any(|field| field == "body.token"));
    assert_eq!(draft.body, body, "draft must not be mutated");
    assert!(exported
        .diagnostics
        .iter()
        .all(|diag| !diag.message.contains("C1E-R2-EXPORT")));

    let temp = TempDir::new().unwrap();
    let app: Application = compose_with_keychain(
        temp.path().join("workspace"),
        Arc::new(MemoryKeychain::new()),
    )
    .unwrap();
    app.workspace_open().await.unwrap();
    let mut save_draft = draft.clone();
    save_draft.name = None;
    save_draft.base_revision = None;
    let saved = app.request_save(save_draft).await.unwrap();
    let saved_export = app
        .request_export_curl(Some(saved.id.as_str()), None)
        .await
        .unwrap();
    let saved_dto: RequestExportCurlResponse = saved_export.clone().into();
    assert_no_sentinel(
        &serde_json::to_string(&saved_dto).unwrap(),
        &sentinels,
        "saved XML opaque export response",
    );
    assert_no_sentinel(
        &saved_export.curl,
        &sentinels,
        "saved XML opaque export curl",
    );
    assert!(saved_export.curl.contains("password=[REDACTED]"));
    assert!(saved_export.curl.contains(r#"token="[REDACTED]""#));
    assert!(saved_export.curl.contains("<name>Ada</name>"));
    assert_eq!(
        draft.body, body,
        "draft must not be mutated by saved export"
    );
    assert!(saved_export
        .diagnostics
        .iter()
        .all(|diag| !diag.message.contains("C1E-R2-EXPORT")));
}
