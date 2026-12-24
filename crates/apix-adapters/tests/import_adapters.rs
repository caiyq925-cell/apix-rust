//! Synthetic import adapter fixtures: cURL, HAR 1.2, Postman v2.1/v3 and OpenAPI 3.0/3.1.

use apix_adapters::import::UnifiedImportParser;
use apix_core::domain::{
    error_codes, BodyKind, ImportInputFile, ImportKind, ImportPlanInput, MappingCategory,
    MultipartFieldKind,
};
use apix_core::ports::ImportParser;

fn parse_text(kind: ImportKind, text: &str) -> apix_core::domain::ParsedImport {
    UnifiedImportParser
        .parse(&ImportPlanInput {
            kind,
            display_name: None,
            text: Some(text.to_owned()),
            files: Vec::new(),
        })
        .expect("import should parse")
}

fn parse_files(kind: ImportKind, files: Vec<(&str, &str)>) -> apix_core::domain::ParsedImport {
    UnifiedImportParser
        .parse(&ImportPlanInput {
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
        })
        .expect("import should parse")
}

fn parse_error(kind: ImportKind, text: &str) -> String {
    UnifiedImportParser
        .parse(&ImportPlanInput {
            kind,
            display_name: None,
            text: Some(text.to_owned()),
            files: Vec::new(),
        })
        .expect_err("import should fail")
        .code
}

#[test]
fn curl_supports_all_seven_methods_and_shell_quoting_continuations() {
    for method in ["GET", "POST", "PUT", "DELETE", "PATCH", "HEAD", "OPTIONS"] {
        let parsed = parse_text(
            ImportKind::Auto,
            &format!("curl -X {method} https://example.test/method"),
        );
        assert_eq!(parsed.format.as_str(), "curl");
        let draft = parsed.items[0].draft.as_ref().unwrap();
        assert_eq!(draft.method, method);
        assert_eq!(parsed.items[0].status, MappingCategory::Complete);
    }
    let command = "curl \\\n  -X POST 'https://example.test/items?tag=a&tag=b' \\\n  -H \"X-Quoted: a value\" \\\n  -H 'Content-Type: application/json' \\\n  --data-raw '{\"name\":\"Ada\",\"quote\":\"single'\\''quote\"}'";
    let parsed = parse_text(ImportKind::Curl, command);
    let draft = parsed.items[0].draft.as_ref().unwrap();
    assert_eq!(draft.url, "https://example.test/items");
    assert_eq!(draft.query.len(), 2);
    assert!(draft
        .query
        .iter()
        .all(|row| row.enabled && row.key == "tag"));
    assert_eq!(draft.body_kind, BodyKind::Json);
    assert!(draft.body.contains("single'quote"));
    assert!(draft
        .headers
        .iter()
        .any(|row| row.key == "X-Quoted" && row.value == "a value"));
    let preview = &parsed.items[0].preview_url;
    assert!(preview.contains("tag=a") && preview.contains("tag=b"));
}

#[test]
fn curl_maps_json_raw_urlencoded_form_get_and_redacts_sensitive_inputs() {
    let json = parse_text(
        ImportKind::Curl,
        "curl -X POST https://example.test/json -H 'Content-Type: application/json' -d '{\"password\":\"hide\",\"name\":\"Ada\"}'",
    );
    let draft = json.items[0].draft.as_ref().unwrap();
    assert_eq!(draft.body_kind, BodyKind::Json);
    assert!(!draft.body.contains("hide"));
    assert!(draft.body.contains("[REDACTED]"));
    assert!(json.items[0]
        .diagnostics
        .iter()
        .any(|diag| diag.category == MappingCategory::UnrecognizedAuth));

    let raw = parse_text(
        ImportKind::Curl,
        "curl https://example.test/raw -H 'Content-Type: text/plain' --data-raw 'hello world'",
    );
    assert_eq!(
        raw.items[0].draft.as_ref().unwrap().body_kind,
        BodyKind::Raw
    );
    assert_eq!(raw.items[0].draft.as_ref().unwrap().body, "hello world");

    let form = parse_text(
        ImportKind::Curl,
        "curl -X POST 'https://u:p@example.test/form?token=secret&ok=1' -H 'Authorization: Bearer topsecret' -H 'Cookie: sid=secret' -H 'X-Keep: yes' -H 'Content-Type: application/x-www-form-urlencoded' -u user:pass -b sid=abc -d 'password=hide&name=Ada'",
    );
    let draft = form.items[0].draft.as_ref().unwrap();
    assert_eq!(draft.url, "https://example.test/form");
    assert_eq!(draft.query[0].key, "token");
    assert_eq!(draft.query[0].value, "[REDACTED]");
    assert_eq!(draft.query[1].value, "1");
    assert!(!draft
        .headers
        .iter()
        .any(|row| row.key.eq_ignore_ascii_case("authorization")));
    assert!(!draft
        .headers
        .iter()
        .any(|row| row.key.eq_ignore_ascii_case("cookie")));
    assert!(draft.headers.iter().any(|row| row.key == "X-Keep"));
    assert_eq!(draft.body_kind, BodyKind::FormUrlEncoded);
    assert!(draft.form_fields.iter().all(|row| row.value != "hide"));
    let serialized = format!(
        "{:?}",
        (
            draft.url.clone(),
            draft.query.clone(),
            draft.headers.clone(),
            draft.form_fields.clone(),
            form.items[0].diagnostics.clone(),
            form.items[0].preview_url.clone()
        )
    );
    for secret in ["topsecret", "hide", "sid=secret", "user:pass"] {
        assert!(!serialized.contains(secret), "secret leaked: {secret}");
    }
    assert!(
        form.items[0]
            .diagnostics
            .iter()
            .filter(|diag| diag.category == MappingCategory::UnrecognizedAuth)
            .count()
            >= 3
    );

    let get = parse_text(
        ImportKind::Curl,
        "curl -G https://example.test/search -d 'q=hello world' -d 'page=2'",
    );
    let draft = get.items[0].draft.as_ref().unwrap();
    assert_eq!(draft.method, "GET");
    assert_eq!(draft.body_kind, BodyKind::None);
    assert_eq!(draft.query.len(), 2);
    assert_eq!(
        draft.query[0],
        apix_core::domain::KeyValue::enabled("q", "hello world")
    );
    assert_eq!(
        draft.query[1],
        apix_core::domain::KeyValue::enabled("page", "2")
    );
    assert!(get.items[0].diagnostics.is_empty());
}

#[test]
fn curl_multipart_file_data_binary_and_unknown_options_report_safely() {
    let parsed = parse_text(
        ImportKind::Curl,
        "curl -X POST https://example.test/upload -F 'note=hello' -F 'file=@C:\\secret\\path\\report.txt;type=text/plain' -F 'token=abc' --data-binary @C:\\secret\\body.bin --compressed --unknown-flag value",
    );
    let draft = parsed.items[0].draft.as_ref().unwrap();
    assert_eq!(draft.body_kind, BodyKind::FormData);
    let file = draft
        .multipart_fields
        .iter()
        .find(|field| field.kind == MultipartFieldKind::File)
        .unwrap();
    assert!(!file.enabled);
    assert_eq!(file.file_name.as_deref(), Some("report.txt"));
    assert_eq!(file.content_type.as_deref(), Some("text/plain"));
    let token = draft
        .multipart_fields
        .iter()
        .find(|field| field.key == "token")
        .unwrap();
    assert_eq!(token.value, "[REDACTED]");
    let categories: Vec<MappingCategory> = parsed.items[0]
        .diagnostics
        .iter()
        .map(|diag| diag.category)
        .collect();
    assert!(categories.contains(&MappingCategory::Partial));
    assert!(categories.contains(&MappingCategory::UnrecognizedAuth));
    assert!(categories.contains(&MappingCategory::Unsupported));
    let debug = format!("{:?}", parsed.items[0]);
    assert!(!debug.contains("C:\\\\secret"));
    assert!(!debug.contains("abc"));
}

#[test]
fn curl_invalid_inputs_and_source_keys_are_stable() {
    assert_eq!(
        parse_error(ImportKind::Curl, "curl 'unterminated"),
        error_codes::IMPORT_INVALID
    );
    assert_eq!(
        parse_error(ImportKind::Curl, "not a curl command"),
        error_codes::IMPORT_UNSUPPORTED
    );
    let first = parse_text(ImportKind::Curl, "curl 'https://example.test/a?x=1'");
    let second = parse_text(ImportKind::Curl, "curl 'https://example.test/a?x=1'");
    assert_eq!(
        first.items[0].source.as_ref().unwrap().key,
        second.items[0].source.as_ref().unwrap().key
    );
    assert!(first.items[0]
        .source
        .as_ref()
        .unwrap()
        .key
        .starts_with("curl:"));
}

#[test]
fn har_imports_requests_bodies_redacts_headers_and_reports_ignored_data() {
    let har = r#"{
      "log": {
        "version": "1.2",
        "creator": {"name": "test"},
        "entries": [
          {
            "comment": "Create item",
            "request": {
              "method": "POST",
              "url": "https://example.test/items?a=1&a=2",
              "queryString": [{"name": "a", "value": "1"}, {"name": "b", "value": "2"}],
              "headers": [
                {"name": "Content-Type", "value": "application/json"},
                {"name": "Authorization", "value": "Bearer supersecret"},
                {"name": "X-Trace", "value": "trace"}
              ],
              "cookies": [{"name": "sid", "value": "cookie-secret"}],
              "postData": {
                "mimeType": "application/json",
                "text": "{\"name\":\"Ada\",\"token\":\"body-secret\"}",
                "params": [{"name": "ignored", "value": "duplicate"}]
              }
            },
            "response": {"status": 200},
            "timings": {"send": 1}
          },
          {
            "request": {
              "method": "POST",
              "url": "https://example.test/form",
              "headers": [{"name": "Content-Type", "value": "application/x-www-form-urlencoded"}],
              "postData": {"mimeType": "application/x-www-form-urlencoded", "text": "x=1&x=2&password=hide"}
            }
          },
          {"comment": "Broken entry"}
        ]
      }
    }"#;
    let parsed = parse_text(ImportKind::Auto, har);
    assert_eq!(parsed.format.as_str(), "har");
    assert_eq!(parsed.version, "1.2");
    assert_eq!(parsed.items.len(), 3);
    assert_eq!(parsed.items[2].status, MappingCategory::Unsupported);
    let first = parsed.items[0].draft.as_ref().unwrap();
    assert_eq!(first.url, "https://example.test/items");
    assert_eq!(first.query.len(), 3);
    assert!(first.query[0].enabled && first.query[0].value == "1");
    assert!(first.query[1].enabled && first.query[1].value == "2");
    assert_eq!(first.query[2].key, "b");
    assert!(!first.query[2].enabled);
    assert!(parsed.items[0]
        .diagnostics
        .iter()
        .any(|diag| diag.category == MappingCategory::SourceConflict));
    assert!(first.headers.iter().any(|row| row.key == "X-Trace"));
    assert!(!first
        .headers
        .iter()
        .any(|row| row.key.eq_ignore_ascii_case("authorization")));
    assert_eq!(first.body_kind, BodyKind::Json);
    assert!(!first.body.contains("body-secret"));
    assert!(!first.body.contains("ignored"));
    assert!(parsed.items[0]
        .diagnostics
        .iter()
        .any(|diag| diag.message.contains("postData.params")));
    let second = parsed.items[1].draft.as_ref().unwrap();
    assert_eq!(second.body_kind, BodyKind::FormUrlEncoded);
    assert_eq!(second.form_fields.len(), 3);
    assert_eq!(second.form_fields[2].value, "[REDACTED]");
    assert!(parsed.report.summary.unsupported >= 2);
    let debug = format!("{:?}", parsed);
    assert!(!debug.contains("supersecret"));
    assert!(!debug.contains("cookie-secret"));
    assert!(!debug.contains("body-secret"));
    assert!(!debug.contains("hide"));
}

#[test]
fn har_rejects_malformed_json_bad_version_and_too_many_entries() {
    assert_eq!(
        parse_error(ImportKind::Har, "{bad"),
        error_codes::IMPORT_INVALID
    );
    assert_eq!(
        parse_error(ImportKind::Har, r#"{"log":{"version":"1.1","entries":[]}}"#),
        error_codes::IMPORT_UNSUPPORTED
    );
    let many = format!(
        r#"{{"log":{{"version":"1.2","entries":[{}]}}}}"#,
        (0..10001).map(|_| "{}").collect::<Vec<_>>().join(",")
    );
    assert_eq!(
        parse_error(ImportKind::Har, &many),
        error_codes::IMPORT_TOO_LARGE
    );
}

#[test]
fn postman_v21_parses_nested_folders_queries_bodies_scripts_auth_and_unknowns() {
    let collection = r#"{
      "info": {
        "name": "Lab Collection",
        "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
      },
      "auth": {"type": "bearer", "bearer": [{"key": "token", "value": "{{apiToken}}"}]},
      "event": [{"listen": "prerequest", "script": {"type": "text/javascript", "exec": ["collectionScript();"]}}],
      "variable": [
        {"key": "baseUrl", "value": "https://example.test"},
        {"key": "apiToken", "value": "plain-secret-token", "type": "secret"},
        {"key": "bad-name", "value": "x"}
      ],
      "item": [
        {
          "name": "Users",
          "auth": {"type": "basic", "basic": [{"key": "username", "value": "u"}]},
          "event": [{"listen": "test", "script": {"exec": ["folderTest();"]}}],
          "item": [
            {
              "name": "Create user",
              "uid": "stable-uid-1",
              "event": [
                {"listen": "prerequest", "script": {"exec": ["pm.variables.set('x', '1');"]}},
                {"listen": "test", "script": {"exec": ["pm.test('ok', function () {});"]}}
              ],
              "request": {
                "method": "POST",
                "auth": {"type": "apikey", "apikey": [{"key": "value", "value": "literal-secret"}]},
                "url": {
                  "raw": "{{baseUrl}}/users?role=admin&tag=a&tag=b",
                  "host": ["{{baseUrl}}"],
                  "path": ["users"],
                  "query": [
                    {"key": "role", "value": "admin"},
                    {"key": "tag", "value": "unused-definition"},
                    {"key": "optional", "value": "keep-disabled", "disabled": true}
                  ]
                },
                "header": [
                  {"key": "Content-Type", "value": "application/json"},
                  {"key": "X-Disabled", "value": "off", "disabled": true},
                  {"key": "Authorization", "value": "Bearer header-secret"}
                ],
                "body": {
                  "mode": "raw",
                  "raw": "{\"name\":\"Ada\",\"password\":\"body-secret\"}",
                  "options": {"raw": {"language": "json"}}
                }
              },
              "response": [{"name": "ok", "code": 200}],
              "extraUnknown": {"ignored": true}
            },
            {
              "name": "Form request",
              "request": {
                "method": "POST",
                "url": "https://example.test/form",
                "body": {
                  "mode": "urlencoded",
                  "urlencoded": [
                    {"key": "name", "value": "Ada"},
                    {"key": "token", "value": "form-secret"},
                    {"key": "disabled", "value": "x", "disabled": true}
                  ]
                }
              }
            },
            {
              "name": "Upload request",
              "request": {
                "method": "POST",
                "url": "https://example.test/upload",
                "body": {
                  "mode": "formdata",
                  "formdata": [
                    {"key": "note", "value": "hello", "type": "text"},
                    {"key": "upload", "type": "file", "src": "/tmp/some/report.txt"}
                  ]
                }
              }
            }
          ]
        }
      ]
    }"#;
    let parsed = parse_text(ImportKind::Auto, collection);
    assert_eq!(parsed.format.as_str(), "postmanV21");
    assert_eq!(parsed.version, "2.1");
    assert_eq!(parsed.collection_name, "Lab Collection");
    assert_eq!(parsed.items.len(), 3);
    let create = &parsed.items[0];
    assert_eq!(create.folder_path, vec!["Users".to_owned()]);
    assert_eq!(
        create.source.as_ref().unwrap().key,
        "postmanV21:uid:stable-uid-1"
    );
    assert_eq!(create.status, MappingCategory::Partial);
    let draft = create.draft.as_ref().unwrap();
    assert_eq!(draft.url, "{{baseUrl}}/users");
    assert_eq!(draft.query.len(), 4);
    assert_eq!(
        draft.query[0],
        apix_core::domain::KeyValue::enabled("role", "admin")
    );
    assert_eq!(
        draft.query[1],
        apix_core::domain::KeyValue::enabled("tag", "a")
    );
    assert_eq!(
        draft.query[2],
        apix_core::domain::KeyValue::enabled("tag", "b")
    );
    assert_eq!(draft.query[3].key, "optional");
    assert!(!draft.query[3].enabled);
    assert!(create
        .diagnostics
        .iter()
        .any(|diag| diag.category == MappingCategory::SourceConflict));
    assert!(draft
        .headers
        .iter()
        .any(|row| row.key == "X-Disabled" && !row.enabled));
    assert!(!draft
        .headers
        .iter()
        .any(|row| row.key.eq_ignore_ascii_case("authorization")));
    assert_eq!(draft.body_kind, BodyKind::Json);
    assert!(!draft.body.contains("body-secret"));
    assert_eq!(
        draft.hooks.pre_request.as_deref(),
        Some("pm.variables.set('x', '1');")
    );
    assert_eq!(
        draft.hooks.post_response.as_deref(),
        Some("pm.test('ok', function () {});")
    );
    assert!(create
        .diagnostics
        .iter()
        .any(|diag| diag.category == MappingCategory::LostScript && diag.preserved));
    assert!(create
        .diagnostics
        .iter()
        .any(|diag| diag.category == MappingCategory::UnrecognizedAuth));
    assert!(create
        .diagnostics
        .iter()
        .any(|diag| diag.category == MappingCategory::Unsupported));
    assert!(parsed
        .collection_variables
        .iter()
        .any(|row| row.key == "baseUrl" && row.value == "https://example.test"));
    let token = parsed
        .collection_variables
        .iter()
        .find(|row| row.key == "apiToken")
        .unwrap();
    assert_eq!(token.value, "");
    assert!(!parsed
        .collection_variables
        .iter()
        .any(|row| row.key == "bad-name"));
    let form = parsed.items[1].draft.as_ref().unwrap();
    assert_eq!(form.body_kind, BodyKind::FormUrlEncoded);
    assert_eq!(form.form_fields.len(), 3);
    assert_eq!(form.form_fields[1].value, "[REDACTED]");
    assert!(!form.form_fields[2].enabled);
    let upload = parsed.items[2].draft.as_ref().unwrap();
    assert_eq!(upload.body_kind, BodyKind::FormData);
    let file = upload
        .multipart_fields
        .iter()
        .find(|field| field.kind == MultipartFieldKind::File)
        .unwrap();
    assert!(!file.enabled);
    assert_eq!(file.file_name.as_deref(), Some("report.txt"));
    let report = &parsed.report;
    assert!(report.summary.lost_script >= 3);
    assert!(report.summary.unrecognized_auth >= 2);
    let debug = format!("{:?}", parsed);
    for secret in [
        "plain-secret-token",
        "literal-secret",
        "header-secret",
        "form-secret",
        "body-secret",
    ] {
        assert!(!debug.contains(secret), "secret leaked: {secret}");
    }
    assert!(!debug.contains("/tmp/some"));
}

#[test]
fn postman_v21_rejects_wrong_schema_and_malformed_json() {
    assert_eq!(
        parse_error(ImportKind::PostmanV21, "{bad"),
        error_codes::IMPORT_INVALID
    );
    assert_eq!(
        parse_error(
            ImportKind::PostmanV21,
            r#"{"info":{"name":"x","schema":"https://schema.getpostman.com/json/collection/v2.0.0/collection.json"},"item":[]}"#
        ),
        error_codes::IMPORT_UNSUPPORTED
    );
}

#[test]
fn postman_v21_path_source_key_is_stable_without_uid() {
    let fixture = r#"{"info":{"name":"S","schema":"https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},"item":[{"name":"Folder","item":[{"name":"Req","request":{"method":"GET","url":"https://example.test/"}}]}]}"#;
    let first = parse_text(ImportKind::PostmanV21, fixture);
    let second = parse_text(ImportKind::PostmanV21, fixture);
    assert_eq!(
        first.items[0].source.as_ref().unwrap().key,
        "postmanV21:path:Folder/Req"
    );
    assert_eq!(
        first.items[0].source.as_ref().unwrap().key,
        second.items[0].source.as_ref().unwrap().key
    );
}

#[test]
fn postman_v3_directory_imports_hierarchy_queries_and_reports_resources() {
    let files = vec![
        (".resources/definition.yaml", "$kind: collection\nname: Local Collection\nvariables:\n  - key: baseUrl\n    value: https://example.test\n"),
        ("Users/.resources/definition.yaml", "$kind: collection\ndescription: ''\n"),
        ("Users/list.request.yaml", "$kind: http-request\nurl: '{{baseUrl}}/users'\nmethod: GET\nqueryParams:\n  - key: page\n    value: ''\n  - key: q\n    value: ''\n  - key: present\n    value: 'x'\nheaders:\n  - key: X-Test\n    value: '1'\n  - key: Authorization\n    value: 'Bearer secret-token'\nexamples: ./.resources/list.resources/examples\norder: 1000\n"),
        ("Users/create.request.yaml", "$kind: http-request\nname: Create User\nurl: '{{baseUrl}}/users?present=x'\nmethod: POST\nbody:\n  type: json\n  content: '{\"name\":\"Ada\"}'\nunknownField: true\n"),
        ("Missing/.resources/definition.yaml", "$kind: collection\n"),
        ("Missing/upload.request.yaml", "$kind: http-request\nurl: '{{baseUrl}}/upload'\nmethod: POST\nbody:\n  type: file\n"),
        ("Missing/.resources/example.example.yaml", "$kind: http-example\nrequest: {}\n"),
        ("globals.yaml", "values: []\n"),
        ("vars.dataset.yaml", "rows: []\n"),
        ("scripts/pre.js", "console.log('never');\n"),
        ("mock/config.yaml", "mode: local\n"),
    ];
    let parsed = parse_files(ImportKind::Auto, files);
    assert_eq!(parsed.format.as_str(), "postmanV3");
    assert_eq!(parsed.collection_name, "Local Collection");
    assert_eq!(parsed.items.len(), 3);
    let list = parsed
        .items
        .iter()
        .find(|item| item.source.as_ref().unwrap().key == "postmanV3:Users/list")
        .unwrap();
    assert_eq!(list.folder_path, vec!["Users".to_owned()]);
    let draft = list.draft.as_ref().unwrap();
    assert_eq!(draft.url, "{{baseUrl}}/users");
    assert_eq!(draft.query.len(), 3);
    assert_eq!(draft.query[0].key, "page");
    assert!(!draft.query[0].enabled);
    assert_eq!(draft.query[2].key, "present");
    assert!(!draft.query[2].enabled);
    assert!(list
        .diagnostics
        .iter()
        .any(|diag| diag.category == MappingCategory::SourceConflict));
    assert!(!draft
        .headers
        .iter()
        .any(|row| row.key.eq_ignore_ascii_case("authorization")));
    assert!(list
        .diagnostics
        .iter()
        .any(|diag| diag.category == MappingCategory::SourceConflict
            && diag.message.contains("missing resource")));
    let create = parsed
        .items
        .iter()
        .find(|item| item.source.as_ref().unwrap().key == "postmanV3:Users/create")
        .unwrap();
    assert_eq!(create.name, "Create User");
    assert_eq!(create.draft.as_ref().unwrap().query.len(), 1);
    assert!(create.draft.as_ref().unwrap().query[0].enabled);
    assert_eq!(create.draft.as_ref().unwrap().body_kind, BodyKind::Json);
    assert!(create
        .diagnostics
        .iter()
        .any(|diag| diag.category == MappingCategory::Unsupported));
    assert!(parsed
        .report
        .entries
        .iter()
        .any(|entry| entry.source_path == ".resources/**/examples"));
    assert!(parsed
        .report
        .entries
        .iter()
        .any(|entry| entry.source_path == "environment/globals files"));
    assert!(parsed
        .report
        .entries
        .iter()
        .any(|entry| entry.source_path == "dataset files"));
    assert!(parsed
        .report
        .entries
        .iter()
        .any(|entry| entry.source_path == "mock resources"));
    assert!(parsed
        .report
        .entries
        .iter()
        .any(|entry| entry.source_path == "script resources"));
    assert!(parsed
        .collection_variables
        .iter()
        .any(|row| row.key == "baseUrl"));
    let debug = format!("{:?}", parsed);
    assert!(!debug.contains("secret-token"));
}

#[test]
fn postman_v3_rejects_path_traversal_yaml_anchors_and_reports_duplicate_ids() {
    let traversal = UnifiedImportParser.parse(&ImportPlanInput {
        kind: ImportKind::Auto,
        display_name: None,
        text: None,
        files: vec![ImportInputFile {
            path: "../escape.request.yaml".into(),
            content: "$kind: http-request\nurl: https://example.test/\nmethod: GET\n".into(),
        }],
    });
    assert_eq!(traversal.unwrap_err().code, error_codes::IMPORT_INVALID);

    let anchor = UnifiedImportParser.parse(&ImportPlanInput {
        kind: ImportKind::PostmanV3,
        display_name: None,
        text: None,
        files: vec![ImportInputFile {
            path: ".resources/definition.yaml".into(),
            content: "$kind: collection\nname: &name Anchored\nvariables: *name\n".into(),
        }],
    });
    assert_eq!(anchor.unwrap_err().code, error_codes::IMPORT_UNSUPPORTED);

    let parsed = parse_files(
        ImportKind::PostmanV3,
        vec![
            (".resources/definition.yaml", "$kind: collection\nname: Dup\n"),
            (
                "a.request.yaml",
                "$kind: http-request\nid: same-id\nurl: https://example.test/a\nmethod: GET\n",
            ),
            (
                "b.request.yaml",
                "$kind: http-request\nid: same-id\nurl: https://example.test/b\nmethod: GET\n$ref: ./missing.yaml\n",
            ),
        ],
    );
    assert_eq!(parsed.items.len(), 2);
    assert!(parsed.items[1]
        .diagnostics
        .iter()
        .any(|diag| diag.category == MappingCategory::SourceConflict));
    assert!(parsed
        .report
        .entries
        .iter()
        .any(|entry| entry.message.contains("Duplicate resource id")));
}

#[test]
fn postman_v3_missing_folder_definition_is_reported_and_implicit_folder_created() {
    let parsed = parse_files(
        ImportKind::PostmanV3,
        vec![
            (
                ".resources/definition.yaml",
                "$kind: collection\nname: Missing Defs\n",
            ),
            (
                "Implicit/req.request.yaml",
                "$kind: http-request\nurl: https://example.test/x\nmethod: GET\n",
            ),
        ],
    );
    assert_eq!(parsed.items.len(), 1);
    assert_eq!(parsed.items[0].folder_path, vec!["Implicit".to_owned()]);
    assert!(parsed.items[0]
        .diagnostics
        .iter()
        .any(|diag| diag.message.contains("missing its definition")));
    assert_eq!(parsed.items[0].status, MappingCategory::Partial);
}

#[test]
fn exported_curl_roundtrips_newline_single_quote_and_backslash_safely() {
    let draft = apix_core::domain::RequestDraft {
        id: None,
        name: Some("Quote test".into()),
        method: "POST".into(),
        url: "https://example.test/echo".into(),
        query: vec![apix_core::domain::KeyValue::enabled("q", "a b")],
        headers: vec![apix_core::domain::KeyValue::enabled("X-Test", "it's ok")],
        body_kind: BodyKind::Raw,
        body: "line one\nline 'two' \\ slash".into(),
        form_fields: vec![],
        path_params: vec![],
        multipart_fields: vec![],
        body_file_name: None,
        graphql_variables: String::new(),
        graphql_operation_name: None,
        variables: vec![],
        hooks: apix_core::domain::RequestHooks::default(),
        timeout_ms: 30_000,
        base_revision: None,
        auth_mode: None,
        auth_ref: None,
        network: None,
    };
    let exported = apix_core::domain::export_request_curl(&draft).unwrap();
    let reparsed = parse_text(ImportKind::Curl, &exported.curl);
    let parsed = reparsed.items[0].draft.as_ref().unwrap();
    assert_eq!(parsed.method, "POST");
    assert_eq!(parsed.url, "https://example.test/echo");
    assert_eq!(
        parsed.query,
        vec![apix_core::domain::KeyValue::enabled("q", "a b")]
    );
    assert!(parsed
        .headers
        .iter()
        .any(|row| row.key == "X-Test" && row.value == "it's ok"));
    assert_eq!(parsed.body_kind, BodyKind::Raw);
    assert_eq!(parsed.body, "line one\nline 'two' \\ slash");
}
