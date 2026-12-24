//! S1a v2 domain model, pure v1→v2 mapping and strict validation tests.

use super::*;

fn revision(hex: char) -> String {
    format!("rev-{}", hex.to_string().repeat(32))
}

fn sample_v1_request() -> RequestDefinition {
    RequestDefinition {
        id: RequestId("req-0123456789abcdef0123456789abcdef".into()),
        revision: revision('a'),
        name: Some("Get user".into()),
        method: "post".into(),
        url: "{{baseUrl}}/users/{id}".into(),
        query: vec![KeyValue::enabled("q", "1")],
        headers: vec![KeyValue {
            key: "X-Off".into(),
            value: "disabled".into(),
            enabled: false,
        }],
        body_kind: BodyKind::FormData,
        body: String::new(),
        form_fields: vec![],
        path_params: vec![KeyValue::enabled("id", "42")],
        multipart_fields: vec![MultipartField {
            key: "file".into(),
            kind: MultipartFieldKind::Text,
            value: "hello".into(),
            file_name: None,
            content_type: None,
            enabled: true,
        }],
        body_file_name: None,
        graphql_variables: String::new(),
        graphql_operation_name: None,
        variables: vec![KeyValue {
            key: "disabled bad".into(),
            value: "kept".into(),
            enabled: false,
        }],
        hooks: RequestHooks {
            pre_request: Some("pm.test = 1".into()),
            post_response: None,
        },
        timeout_ms: 1234,
        auth_mode: Some(AuthMode::Config),
        auth_ref: Some("auth-0123456789abcdef0123456789abcdef".into()),
        network: Some(RequestNetwork {
            follow_redirects: Some(false),
            max_redirects: Some(0),
            proxy_mode: Some(RequestProxyMode::Direct),
            ..RequestNetwork::default()
        }),
        import_source: Some(ImportSource::new(
            ImportFormat::Openapi,
            "openapi:POST /users",
        )),
    }
}

fn sample_v2_request() -> RequestDefinitionV2 {
    migrate_request_v1_to_v2(&sample_v1_request())
}

#[test]
fn v2_version_constants_are_explicit_and_independent() {
    assert_eq!(limits::WORKSPACE_FORMAT_VERSION, 1);
    assert_eq!(limits::WORKSPACE_FORMAT_VERSION_V2, 2);
    assert_eq!(limits::MAX_SUPPORTED_WORKSPACE_FORMAT_VERSION, 2);
    assert_eq!(
        crate::contract::WORKSPACE_FORMAT_VERSION_V2,
        limits::WORKSPACE_FORMAT_VERSION_V2
    );
    assert_eq!(error_codes::WORKSPACE_READ_ONLY, "WORKSPACE_READ_ONLY");
    assert_eq!(error_codes::MIGRATION_CONFLICT, "MIGRATION_CONFLICT");
}

#[test]
fn error_constructors_are_fixed_retryable_false_and_path_free() {
    let read_only = AppError::workspace_read_only();
    assert_eq!(read_only.code, "WORKSPACE_READ_ONLY");
    assert!(!read_only.retryable);
    assert_eq!(
        read_only.message,
        "Workspace formatVersion 1 is read-only; migrate to formatVersion 2 before writing"
    );
    assert!(read_only.field_errors.is_empty());
    assert!(read_only.details.is_empty());
    let conflict = AppError::migration_conflict();
    assert_eq!(conflict.code, "MIGRATION_CONFLICT");
    assert!(!conflict.retryable);
    assert_eq!(conflict.message, "Workspace migration plan has conflicts");
}

#[test]
fn pure_request_mapping_preserves_every_v1_field_without_fabricating_values() {
    let source = sample_v1_request();
    let mapped = migrate_request_v1_to_v2(&source);
    assert_eq!(mapped.id, source.id);
    assert_eq!(mapped.revision, source.revision);
    assert_eq!(mapped.name, source.name);
    assert_eq!(mapped.description, None);
    assert_eq!(mapped.metadata.tags, Vec::<String>::new());
    assert_eq!(mapped.metadata.created_at, None);
    assert_eq!(mapped.metadata.updated_at, None);
    assert_eq!(mapped.metadata.updated_by, None);
    assert_eq!(mapped.metadata.operation_key, None);
    assert_eq!(mapped.metadata.source, source.import_source);
    assert_eq!(mapped.content.protocol, ProtocolType::Http);
    assert_eq!(
        mapped.content.auth,
        Some(AuthEnvelopeV2 {
            mode: Some(AuthMode::Config),
            reference: Some("auth-0123456789abcdef0123456789abcdef".into()),
        })
    );
    assert_eq!(mapped.content.variables, source.variables);
    assert_eq!(
        mapped.content.scripts,
        ScriptsV2 {
            pre_request: Some("pm.test = 1".into()),
            post_response: None,
        }
    );
    assert_eq!(mapped.content.execution.timeout_ms, 1234);
    assert_eq!(mapped.content.execution.network, source.network);
    let http = mapped.http_extension().expect("http extension");
    assert_eq!(http.method, "POST");
    assert_eq!(http.url, source.url);
    assert_eq!(http.query, source.query);
    assert_eq!(http.headers, source.headers);
    assert_eq!(http.body_kind, source.body_kind);
    assert_eq!(http.form_fields, source.form_fields);
    assert_eq!(http.path_params, source.path_params);
    assert_eq!(http.multipart_fields, source.multipart_fields);
    assert_eq!(http.body_file_name, source.body_file_name);
    assert_eq!(http.graphql_variables, source.graphql_variables);
    assert_eq!(http.graphql_operation_name, source.graphql_operation_name);
    assert_eq!(mapped.summary().method, "POST");
    assert_eq!(mapped.summary().url, source.url);

    let migrator = HttpRequestModelMigratorV1ToV2;
    assert_eq!(migrator.migrate_request(&source), mapped);
}

#[test]
fn auth_envelope_preserves_absent_and_explicit_mode_semantics() {
    let mut source = sample_v1_request();
    source.auth_mode = None;
    source.auth_ref = None;
    assert_eq!(migrate_request_v1_to_v2(&source).content.auth, None);

    source.auth_mode = Some(AuthMode::None);
    source.auth_ref = None;
    assert_eq!(
        migrate_request_v1_to_v2(&source).content.auth,
        Some(AuthEnvelopeV2 {
            mode: Some(AuthMode::None),
            reference: None,
        })
    );

    source.auth_mode = None;
    source.auth_ref = Some("auth-0123456789abcdef0123456789abcdef".into());
    assert_eq!(
        migrate_request_v1_to_v2(&source).content.auth,
        Some(AuthEnvelopeV2 {
            mode: None,
            reference: Some("auth-0123456789abcdef0123456789abcdef".into()),
        })
    );

    source.auth_mode = None;
    source.auth_ref = Some(String::new());
    assert_eq!(
        migrate_request_v1_to_v2(&source).content.auth,
        Some(AuthEnvelopeV2 {
            mode: None,
            reference: Some(String::new()),
        })
    );
}

#[test]
fn saved_example_mapping_shrinks_request_content_and_keeps_response() {
    let source_request = sample_v1_request();
    let example = SavedExample {
        id: "ex-0123456789abcdef0123456789abcdef".into(),
        request_id: source_request.id.0.clone(),
        revision: revision('b'),
        order: 2,
        name: "Case".into(),
        request: SavedExampleRequest {
            method: source_request.method.clone(),
            url: source_request.url.clone(),
            query: source_request.query.clone(),
            headers: source_request.headers.clone(),
            body_kind: source_request.body_kind,
            body: source_request.body.clone(),
            form_fields: source_request.form_fields.clone(),
            path_params: source_request.path_params.clone(),
            multipart_fields: source_request.multipart_fields.clone(),
            body_file_name: source_request.body_file_name.clone(),
            graphql_variables: source_request.graphql_variables.clone(),
            graphql_operation_name: source_request.graphql_operation_name.clone(),
            variables: source_request.variables.clone(),
            pre_request_script: source_request.hooks.pre_request.clone(),
            post_response_script: source_request.hooks.post_response.clone(),
            timeout_ms: source_request.timeout_ms,
            auth_mode: source_request.auth_mode,
            auth_ref: source_request.auth_ref.clone(),
            network: source_request.network.clone(),
        },
        response: Some(SavedExampleResponse {
            status: 201,
            headers: vec![SavedResponseHeader {
                key: "Content-Type".into(),
                value: "application/json".into(),
            }],
            body: "{\"ok\":true}".into(),
            body_truncated: false,
            body_invalid_utf8: false,
            body_bytes: 12,
            duration_ms: Some(7),
        }),
    };
    let mapped = migrate_saved_example_v1_to_v2(&example);
    assert_eq!(mapped.id, example.id);
    assert_eq!(mapped.request_id, example.request_id);
    assert_eq!(mapped.revision, example.revision);
    assert_eq!(mapped.order, 2);
    assert_eq!(mapped.name, "Case");
    assert_eq!(mapped.response, example.response);
    assert_eq!(mapped.request.protocol, ProtocolType::Http);
    assert_eq!(mapped.request.execution.timeout_ms, 1234);
    assert_eq!(
        mapped.request.http_extension().unwrap().path_params,
        source_request.path_params
    );
    assert_eq!(
        migrate_saved_example_request_v1_to_v2(&example.request),
        mapped.request
    );
    assert!(validate_saved_example_v2(&mapped).is_empty());
}

#[test]
fn collection_mapping_preserves_nodes_and_upgrades_legacy_request_ids() {
    let folder = "fld-0123456789abcdef0123456789abcdef";
    let request_a = "req-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let request_b = "req-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    let existing = Collection {
        id: "col-0123456789abcdef0123456789abcdef".into(),
        name: "Existing".into(),
        revision: Some(revision('c')),
        auth_mode: AuthMode::Config,
        auth_ref: Some("auth-0123456789abcdef0123456789abcdef".into()),
        nodes: vec![
            CollectionNode::Folder {
                id: folder.into(),
                name: "Auth".into(),
                auth_mode: AuthMode::Inherit,
                auth_ref: None,
                children: vec![CollectionNode::Request {
                    request_id: request_a.into(),
                }],
            },
            CollectionNode::Request {
                request_id: request_b.into(),
            },
        ],
        request_ids: vec![request_a.into(), request_b.into()],
    };
    let mapped = migrate_collection_v1_to_v2(&existing, &revision('d')).unwrap();
    assert_eq!(mapped.revision, revision('c'));
    assert_eq!(mapped.nodes, existing.nodes);
    assert_eq!(mapped.auth_mode, AuthMode::Config);
    assert_eq!(mapped.auth_ref, existing.auth_ref);
    assert_eq!(
        collection_request_ids(&mapped.nodes),
        vec![request_a.to_owned(), request_b.to_owned()]
    );

    let legacy = Collection {
        id: "col-default".into(),
        name: "Default".into(),
        revision: None,
        auth_mode: AuthMode::None,
        auth_ref: None,
        nodes: vec![
            CollectionNode::Request {
                request_id: request_a.into(),
            },
            CollectionNode::Request {
                request_id: request_b.into(),
            },
        ],
        request_ids: vec![request_a.into(), request_b.into()],
    };
    let upgraded = migrate_collection_v1_to_v2(&legacy, &revision('e')).unwrap();
    assert_eq!(upgraded.revision, revision('e'));
    assert_eq!(
        upgraded.nodes,
        vec![
            CollectionNode::Request {
                request_id: request_a.into()
            },
            CollectionNode::Request {
                request_id: request_b.into()
            }
        ]
    );
    let bad_revision = migrate_collection_v1_to_v2(&legacy, "rev-short").unwrap_err();
    assert_eq!(bad_revision.code, "INVALID_INPUT");
    assert_eq!(bad_revision.field_errors[0].field, "revision");

    let bad_ids = legacy_request_ids_to_nodes(&[
        "req-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
        "req-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
        "bad".into(),
    ]);
    assert!(bad_ids.is_err());
}

#[test]
fn request_validation_rejects_protocol_boundaries_and_field_limits() {
    let valid = sample_v2_request();
    assert!(validate_request_definition_v2(&valid).is_empty());

    let mut mismatch = valid.clone();
    mismatch.content.protocol = ProtocolType::WebSocket;
    let issues = validate_request_definition_v2(&mismatch);
    assert!(issues.iter().any(|issue| issue.field == "protocol"));

    let mut bad = valid.clone();
    let ProtocolExtensionV2::Http(http) = &mut bad.content.extension;
    http.method = "TRACE".into();
    http.url = String::new();
    http.headers = vec![KeyValue::enabled("Bad Header", "line\r\nbreak")];
    bad.content.execution.timeout_ms = 0;
    bad.content.execution.network = Some(RequestNetwork {
        max_redirects: Some(21),
        retry_max_attempts: Some(11),
        ..RequestNetwork::default()
    });
    bad.content.variables = vec![KeyValue::enabled("bad-name", "x")];
    bad.content.auth = Some(AuthEnvelopeV2 {
        mode: Some(AuthMode::Config),
        reference: None,
    });
    let fields: Vec<String> = validate_request_definition_v2(&bad)
        .into_iter()
        .map(|issue| issue.field)
        .collect();
    assert!(fields.contains(&"extension.method".to_string()));
    assert!(fields.contains(&"extension.url".to_string()));
    assert!(fields.contains(&"extension.headers[0].value".to_string()));
    assert!(fields.contains(&"execution.timeoutMs".to_string()));
    assert!(fields.contains(&"execution.network.maxRedirects".to_string()));
    assert!(fields.contains(&"execution.network.retryMaxAttempts".to_string()));
    assert!(fields.contains(&"variables[0].key".to_string()));
    assert!(fields.contains(&"auth.ref".to_string()));

    let mut too_long = valid.clone();
    let ProtocolExtensionV2::Http(http) = &mut too_long.content.extension;
    http.url = format!("http://example.test/{}", "a".repeat(limits::MAX_URL_BYTES));
    too_long.content.execution.timeout_ms = limits::MAX_TIMEOUT_MS + 1;
    let issues = validate_request_definition_v2(&too_long);
    assert!(issues.iter().any(|issue| issue.field == "extension.url"));
    assert!(issues
        .iter()
        .any(|issue| issue.field == "execution.timeoutMs"));
}

#[test]
fn metadata_and_description_validation_rejects_bounds_and_invalid_values() {
    let mut request = sample_v2_request();
    request.description = Some("ok\nmultiline".into());
    assert!(validate_request_definition_v2(&request).is_empty());
    request.description = Some(format!("{}a", "x".repeat(MAX_REQUEST_DESCRIPTION_BYTES)));
    assert!(validate_request_definition_v2(&request)
        .iter()
        .any(|issue| issue.field == "description"));
    request.description = Some("nul\0inside".into());
    assert!(validate_request_definition_v2(&request)
        .iter()
        .any(|issue| issue.field == "description"));

    request.description = None;
    request.metadata.tags = (0..=MAX_REQUEST_TAGS)
        .map(|index| format!("tag{index}"))
        .collect();
    assert!(validate_request_definition_v2(&request)
        .iter()
        .any(|issue| issue.field == "metadata.tags"));
    request.metadata.tags = vec!["dup".into(), "dup".into()];
    assert!(validate_request_definition_v2(&request)
        .iter()
        .any(|issue| issue.field == "metadata.tags[1]"));
    request.metadata.tags = vec![" trimmed ".into()];
    assert!(validate_request_definition_v2(&request)
        .iter()
        .any(|issue| issue.field == "metadata.tags[0]"));
    request.metadata.tags = vec![];
    request.metadata.operation_key = Some(format!("{}x", "k".repeat(MAX_OPERATION_KEY_BYTES)));
    assert!(validate_request_definition_v2(&request)
        .iter()
        .any(|issue| issue.field == "metadata.operationKey"));
    request.metadata.operation_key = None;
    request.metadata.created_at = Some("not-a-timestamp".into());
    request.metadata.updated_at = Some("2026-12-24T00:00:00+08:00".into());
    let issues = validate_request_definition_v2(&request);
    assert!(issues
        .iter()
        .any(|issue| issue.field == "metadata.createdAt"));
    assert!(!issues
        .iter()
        .any(|issue| issue.field == "metadata.updatedAt"));
    request.metadata.updated_by = Some(UpdatedByV2::Agent);
    assert_eq!(UpdatedByV2::Agent.as_str(), "agent");
    assert_eq!(UpdatedByV2::parse_str("mcp"), Some(UpdatedByV2::Mcp));
    assert_eq!(UpdatedByV2::parse_str("other"), None);
}

#[test]
fn collection_and_example_validation_rejects_invalid_structures() {
    let collection = CollectionV2 {
        id: "col-0123456789abcdef0123456789abcdef".into(),
        name: "Name".into(),
        revision: revision('f'),
        auth_mode: AuthMode::None,
        auth_ref: None,
        nodes: vec![CollectionNode::Folder {
            id: "fld-0123456789abcdef0123456789abcdef".into(),
            name: " Folder ".into(),
            auth_mode: AuthMode::Config,
            auth_ref: None,
            children: vec![],
        }],
    };
    let issues = validate_collection_v2(&collection);
    assert!(issues.iter().any(|issue| issue.field == "nodes[0].name"));
    assert!(issues.iter().any(|issue| issue.field == "nodes[0].authRef"));

    let bad_collection = CollectionV2 {
        id: "bad".into(),
        name: "bad\nname".into(),
        revision: "rev-1".into(),
        auth_mode: AuthMode::Inherit,
        auth_ref: None,
        nodes: vec![],
    };
    let fields: Vec<String> = validate_collection_v2(&bad_collection)
        .into_iter()
        .map(|issue| issue.field)
        .collect();
    assert!(fields.contains(&"id".to_string()));
    assert!(fields.contains(&"name".to_string()));
    assert!(fields.contains(&"revision".to_string()));
    assert!(fields.contains(&"authMode".to_string()));

    let example = SavedExampleV2 {
        id: "ex-0123456789abcdef0123456789abcdef".into(),
        request_id: "req-0123456789abcdef0123456789abcdef".into(),
        revision: revision('1'),
        order: 0,
        name: " name ".into(),
        request: sample_v2_request().content,
        response: Some(SavedExampleResponse {
            status: 99,
            headers: vec![SavedResponseHeader {
                key: "Bad Header".into(),
                value: "v".into(),
            }],
            body: String::new(),
            body_truncated: false,
            body_invalid_utf8: false,
            body_bytes: 0,
            duration_ms: None,
        }),
    };
    let fields: Vec<String> = validate_saved_example_v2(&example)
        .into_iter()
        .map(|issue| issue.field)
        .collect();
    assert!(fields.contains(&"order".to_string()));
    assert!(fields.contains(&"name".to_string()));
    assert!(fields.contains(&"response.status".to_string()));
    assert!(fields.contains(&"response.headers[0].key".to_string()));

    let mut content_issue = example.clone();
    content_issue.order = 1;
    content_issue.name = "Case".into();
    content_issue.response = None;
    let ProtocolExtensionV2::Http(http) = &mut content_issue.request.extension;
    http.method = "BAD".into();
    let fields: Vec<String> = validate_saved_example_v2(&content_issue)
        .into_iter()
        .map(|issue| issue.field)
        .collect();
    assert!(fields.contains(&"request.extension.method".to_string()));
}

#[test]
fn storage_with_issues_keeps_storage_code_and_field_errors() {
    let error = AppError::storage_with_issues(
        "Stored request file is invalid",
        vec![FieldIssue::new("extension.method", "bad method")],
    );
    assert_eq!(error.code, error_codes::STORAGE_ERROR);
    assert!(!error.retryable);
    assert_eq!(error.message, "Stored request file is invalid");
    assert_eq!(error.field_errors[0].field, "extension.method");
    assert!(error.details.is_empty());
}
