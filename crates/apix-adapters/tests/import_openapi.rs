//! Synthetic OpenAPI 3.0/3.1 import fixtures.

use apix_adapters::import::UnifiedImportParser;
use apix_core::domain::{error_codes, BodyKind, ImportKind, ImportPlanInput, MappingCategory};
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

const OPENAPI_30: &str = r##"{
  "openapi": "3.0.3",
  "info": {"title": "Pet API"},
  "servers": [{"url": "https://{env}.example.test:{port}/v1", "variables": {"env": {"default": "api"}, "port": {"default": "8443"}}}],
  "components": {
    "parameters": {
      "UserId": {"name": "id", "in": "path", "required": true, "schema": {"type": "string", "example": "42"}}
    },
    "requestBodies": {
      "UserBody": {
        "content": {
          "application/json": {
            "schema": {"$ref": "#/components/schemas/User"},
            "example": {"name": "Ada", "password": "body-secret"}
          }
        }
      }
    },
    "schemas": {"User": {"type": "object", "properties": {"name": {"type": "string"}}}},
    "securitySchemes": {"bearer": {"type": "http", "scheme": "bearer"}}
  },
  "security": [{"bearer": []}],
  "paths": {
    "/users/{id}": {
      "get": {
        "summary": "Get user",
        "parameters": [
          {"$ref": "#/components/parameters/UserId"},
          {"name": "verbose", "in": "query", "schema": {"type": "boolean", "default": true}},
          {"name": "optional", "in": "query", "schema": {"type": "string"}},
          {"name": "X-Trace", "in": "header", "schema": {"type": "string", "example": "trace-1"}},
          {"name": "api_key", "in": "header", "required": true, "schema": {"type": "string"}}
        ],
        "responses": {"200": {"description": "ok"}}
      },
      "put": {
        "requestBody": {"$ref": "#/components/requestBodies/UserBody"},
        "responses": {"200": {"description": "ok"}}
      }
    },
    "/form": {
      "post": {
        "requestBody": {
          "content": {
            "application/x-www-form-urlencoded": {
              "schema": {"type": "object", "properties": {"a": {"type": "string"}, "token": {"type": "string"}}}
            }
          }
        },
        "responses": {"200": {"description": "ok"}}
      }
    }
  }
}"##;

const OPENAPI_31_YAML: &str = r##"openapi: 3.1.0
info:
  title: YAML API
servers:
  - url: https://yaml.example.test
webhooks:
  ping:
    post: {}
paths:
  /schema:
    post:
      parameters:
        - name: q
          in: query
          required: true
          schema:
            type: string
      requestBody:
        content:
          application/json:
            schema:
              type: object
              properties:
                name:
                  type: string
              oneOf:
                - type: object
      responses:
        "200":
          description: ok
  /files/{fileId}:
    get:
      responses:
        "200":
          description: ok
  /unsupported:
    trace:
      responses:
        "200":
          description: ok
"##;

#[test]
fn openapi_30_json_maps_servers_refs_parameters_bodies_and_security() {
    let parsed = parse_text(ImportKind::Auto, OPENAPI_30);
    assert_eq!(parsed.format.as_str(), "openapi");
    assert_eq!(parsed.version, "3.0.3");
    assert_eq!(parsed.collection_name, "Pet API");
    assert_eq!(parsed.items.len(), 3);
    let base = parsed
        .collection_variables
        .iter()
        .find(|row| row.key == "baseUrl")
        .unwrap();
    assert_eq!(base.value, "https://api.example.test:8443/v1");
    let confirm = parsed
        .variables_to_confirm
        .iter()
        .find(|row| row.key == "baseUrl")
        .unwrap();
    assert_eq!(confirm.suggested_value, "https://api.example.test:8443/v1");

    let get = parsed
        .items
        .iter()
        .find(|item| item.source.as_ref().unwrap().key == "openapi:GET /users/{id}")
        .unwrap();
    let draft = get.draft.as_ref().unwrap();
    assert_eq!(draft.url, "{{baseUrl}}/users/{id}");
    assert_eq!(draft.path_params[0].key, "id");
    assert_eq!(draft.path_params[0].value, "42");
    assert!(draft
        .query
        .iter()
        .any(|row| row.key == "verbose" && row.enabled && row.value == "true"));
    let optional = draft
        .query
        .iter()
        .find(|row| row.key == "optional")
        .unwrap();
    assert!(!optional.enabled);
    assert_eq!(optional.value, "{{optional}}");
    assert!(draft
        .headers
        .iter()
        .any(|row| row.key == "X-Trace" && row.value == "trace-1"));
    assert!(!draft.headers.iter().any(|row| row.key == "api_key"));
    assert!(get
        .diagnostics
        .iter()
        .any(|diag| diag.category == MappingCategory::UnrecognizedAuth));
    assert!(get
        .diagnostics
        .iter()
        .any(|diag| diag.category == MappingCategory::VariableToConfirm));
    assert!(parsed
        .variables_to_confirm
        .iter()
        .any(|row| row.key == "optional"));
    assert!(parsed
        .collection_variables
        .iter()
        .any(|row| row.key == "optional" && row.value.is_empty()));

    let put = parsed
        .items
        .iter()
        .find(|item| item.source.as_ref().unwrap().key == "openapi:PUT /users/{id}")
        .unwrap();
    let draft = put.draft.as_ref().unwrap();
    assert_eq!(draft.body_kind, BodyKind::Json);
    assert!(draft.body.contains("Ada"));
    assert!(!draft.body.contains("body-secret"));
    assert!(draft.body.contains("[REDACTED]"));

    let form = parsed
        .items
        .iter()
        .find(|item| item.source.as_ref().unwrap().key == "openapi:POST /form")
        .unwrap();
    let draft = form.draft.as_ref().unwrap();
    assert_eq!(draft.body_kind, BodyKind::FormUrlEncoded);
    assert_eq!(draft.form_fields.len(), 2);
    assert_eq!(draft.form_fields[0].value, "");
    assert!(form
        .diagnostics
        .iter()
        .any(|diag| diag.category == MappingCategory::Partial));
    assert!(parsed
        .report
        .entries
        .iter()
        .any(|entry| entry.source_path == "components.securitySchemes.bearer"));
    assert!(parsed
        .report
        .entries
        .iter()
        .any(|entry| entry.source_path == "security"));
    let debug = format!("{:?}", parsed);
    assert!(!debug.contains("body-secret"));
}

#[test]
fn openapi_31_yaml_maps_schema_placeholders_webhooks_and_missing_path_params() {
    let parsed = parse_text(ImportKind::Auto, OPENAPI_31_YAML);
    assert_eq!(parsed.format.as_str(), "openapi");
    assert_eq!(parsed.version, "3.1.0");
    assert_eq!(parsed.collection_name, "YAML API");
    assert_eq!(parsed.items.len(), 2);
    let base = parsed
        .collection_variables
        .iter()
        .find(|row| row.key == "baseUrl")
        .unwrap();
    assert_eq!(base.value, "https://yaml.example.test");

    let schema = parsed
        .items
        .iter()
        .find(|item| item.source.as_ref().unwrap().key == "openapi:POST /schema")
        .unwrap();
    let draft = schema.draft.as_ref().unwrap();
    assert_eq!(draft.body_kind, BodyKind::Json);
    assert_eq!(draft.body, "{}");
    let q = draft.query.iter().find(|row| row.key == "q").unwrap();
    assert!(q.enabled);
    assert_eq!(q.value, "{{q}}");
    assert!(schema
        .diagnostics
        .iter()
        .any(|diag| diag.category == MappingCategory::Partial));
    assert!(schema
        .diagnostics
        .iter()
        .any(|diag| diag.category == MappingCategory::Unsupported));
    assert!(parsed.variables_to_confirm.iter().any(|row| row.key == "q"));

    let files = parsed
        .items
        .iter()
        .find(|item| item.source.as_ref().unwrap().key == "openapi:GET /files/{fileId}")
        .unwrap();
    let draft = files.draft.as_ref().unwrap();
    assert!(draft
        .path_params
        .iter()
        .any(|row| row.key == "fileId" && row.value == "{{p_fileId}}"));
    assert!(files
        .diagnostics
        .iter()
        .any(|diag| diag.category == MappingCategory::VariableToConfirm));
    assert!(parsed
        .variables_to_confirm
        .iter()
        .any(|row| row.key == "p_fileId"));
    assert!(parsed
        .report
        .entries
        .iter()
        .any(|entry| entry.source_path == "webhooks"));
    assert!(parsed
        .report
        .entries
        .iter()
        .any(|entry| entry.message.contains("TRACE")));
}

#[test]
fn openapi_missing_servers_suggests_confirmable_base_url() {
    let parsed = parse_text(
        ImportKind::Openapi,
        r##"{"openapi":"3.0.0","info":{"title":"No Server"},"paths":{"/ping":{"get":{"responses":{}}}}}"##,
    );
    let base = parsed
        .collection_variables
        .iter()
        .find(|row| row.key == "baseUrl")
        .unwrap();
    assert_eq!(base.value, "http://localhost");
    assert!(parsed
        .variables_to_confirm
        .iter()
        .any(|row| row.key == "baseUrl"));
    assert!(parsed
        .report
        .entries
        .iter()
        .any(|entry| entry.category == MappingCategory::TargetConstraint));
}

#[test]
fn openapi_rejects_external_refs_cycles_depth_swagger_and_bad_yaml() {
    let external_http = r##"{"openapi":"3.0.0","info":{"title":"X"},"paths":{"/a":{"get":{"parameters":[{"$ref":"https://evil.test/a"}],"responses":{}}}}}"##;
    assert_eq!(
        parse_error(ImportKind::Openapi, external_http),
        error_codes::IMPORT_UNSUPPORTED
    );
    let external_file = r##"{"openapi":"3.0.0","info":{"title":"X"},"paths":{"/a":{"get":{"parameters":[{"$ref":"file:///etc/passwd"}],"responses":{}}}}}"##;
    assert_eq!(
        parse_error(ImportKind::Openapi, external_file),
        error_codes::IMPORT_UNSUPPORTED
    );
    let external_unused = r##"{"openapi":"3.0.0","info":{"title":"X"},"components":{"schemas":{"A":{"$ref":"http://example.test/a"}}},"paths":{}}"##;
    assert_eq!(
        parse_error(ImportKind::Openapi, external_unused),
        error_codes::IMPORT_UNSUPPORTED
    );

    let cyclic = r##"{"openapi":"3.0.0","info":{"title":"X"},"components":{"parameters":{"A":{"$ref":"#/components/parameters/B"},"B":{"$ref":"#/components/parameters/A"}}},"paths":{"/a":{"get":{"parameters":[{"$ref":"#/components/parameters/A"}],"responses":{}}}}}"##;
    assert_eq!(
        parse_error(ImportKind::Openapi, cyclic),
        error_codes::IMPORT_INVALID
    );

    let mut chain = String::from(
        r##"{"openapi":"3.0.0","info":{"title":"Deep"},"components":{"parameters":{"##,
    );
    for index in 0..34 {
        if index > 0 {
            chain.push(',');
        }
        chain.push_str(&format!(
            "\"P{index}\":{{\"$ref\":\"#/components/parameters/P{}\"}}",
            index + 1
        ));
    }
    chain.push_str(
        r##","P34":{"name":"x","in":"query","schema":{"type":"string"}}}},"paths":{"/a":{"get":{"parameters":[{"$ref":"#/components/parameters/P0"}],"responses":{}}}}}"##,
    );
    assert_eq!(
        parse_error(ImportKind::Openapi, &chain),
        error_codes::IMPORT_TOO_LARGE
    );

    let swagger = r##"{"swagger":"2.0","info":{"title":"Old"},"paths":{}}"##;
    assert_eq!(
        parse_error(ImportKind::Openapi, swagger),
        error_codes::IMPORT_UNSUPPORTED
    );
    assert_eq!(
        parse_error(ImportKind::Openapi, "openapi: [broken"),
        error_codes::IMPORT_INVALID
    );
}

#[test]
fn openapi_rejects_bad_ref_and_handles_multiple_media_and_complex_parameters() {
    let unresolved = r##"{"openapi":"3.0.0","info":{"title":"X"},"paths":{"/a":{"get":{"parameters":[{"$ref":"#/components/parameters/Missing"}],"responses":{}}}}}"##;
    assert_eq!(
        parse_error(ImportKind::Openapi, unresolved),
        error_codes::IMPORT_INVALID
    );

    let multi = r##"{
      "openapi":"3.0.0",
      "info":{"title":"Multi"},
      "servers":[{"url":"https://a.example.test"},{"url":"https://b.example.test"}],
      "paths":{"/m":{"post":{
        "parameters":[{"name":"filter","in":"query","required":true,"schema":{"oneOf":[{"type":"string"},{"type":"number"}]}},{"name":"sid","in":"cookie","schema":{"type":"string"}}],
        "requestBody":{"content":{"application/json":{"example":{"a":1}},"text/plain":{"example":"hello"}}},
        "callbacks":{"cb":{"{$request.body#/url}":{"post":{"responses":{}}}}},
        "responses":{}
      }}}
    }"##;
    let parsed = parse_text(ImportKind::Openapi, multi);
    let item = &parsed.items[0];
    let draft = item.draft.as_ref().unwrap();
    assert_eq!(draft.query[0].key, "filter");
    assert!(draft.query[0].enabled);
    assert!(item
        .diagnostics
        .iter()
        .any(|diag| diag.category == MappingCategory::Unsupported));
    assert!(item
        .diagnostics
        .iter()
        .any(|diag| diag.category == MappingCategory::UnrecognizedAuth));
    assert!(item
        .diagnostics
        .iter()
        .any(|diag| diag.message.contains("media types")));
    assert!(item
        .diagnostics
        .iter()
        .any(|diag| diag.message.contains("callbacks")));
    assert!(parsed
        .report
        .entries
        .iter()
        .any(|entry| entry.message.contains("Multiple OpenAPI servers")));
}
