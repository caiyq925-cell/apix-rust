//! S1a v2 file model strictness and round-trip tests.

use apix_core::domain::{
    auth_secret_ref, build_secret_ref, AuthConfig, AuthId, AuthMode, AuthParams, AuthType,
    BodyKind, CollectionNode, CollectionV2, Environment, EnvironmentId, EnvironmentVariable,
    ExecutionV2, HttpExtensionV2, ImportFormat, ImportSource, KeyValue, MetadataV2, NetworkScope,
    NetworkSettings, PlainVariableScope, ProtocolExtensionV2, ProtocolType, RequestContentV2,
    RequestDefinitionV2, RequestId, RequestNetwork, RequestProxyMode, SavedExampleResponse,
    SavedExampleV2, SavedResponseHeader, ScriptsV2, UpdatedByV2,
};
use serde_yaml_ng::Value;

use super::files::{CollectionFileV2, WorkspaceFileV2};
use super::request_files::{RequestFileV2, SavedExampleFileV2};
use super::*;

const REQ_ID: &str = "req-0123456789abcdef0123456789abcdef";
const REV: &str = "rev-0123456789abcdef0123456789abcdef";
const AUTH_ID: &str = "auth-0123456789abcdef0123456789abcdef";
const COL_ID: &str = "col-0123456789abcdef0123456789abcdef";
const FOLDER_ID: &str = "fld-0123456789abcdef0123456789abcdef";
const ENV_ID: &str = "env-0123456789abcdef0123456789abcdef";
const EX_ID: &str = "ex-0123456789abcdef0123456789abcdef";

fn http_extension() -> HttpExtensionV2 {
    HttpExtensionV2 {
        method: "POST".into(),
        url: "{{base}}/users/{id}".into(),
        query: vec![KeyValue::enabled("q", "1")],
        headers: vec![KeyValue {
            key: "X-Off".into(),
            value: "v".into(),
            enabled: false,
        }],
        body_kind: BodyKind::Json,
        body: "{\"a\":1}".into(),
        form_fields: vec![KeyValue::enabled("form", "value")],
        path_params: vec![KeyValue::enabled("id", "42")],
        multipart_fields: vec![],
        body_file_name: None,
        graphql_variables: String::new(),
        graphql_operation_name: None,
    }
}

fn sample_content() -> RequestContentV2 {
    RequestContentV2 {
        protocol: ProtocolType::Http,
        auth: Some(apix_core::domain::AuthEnvelopeV2 {
            mode: Some(AuthMode::Config),
            reference: Some(AUTH_ID.into()),
        }),
        variables: vec![KeyValue::enabled("base", "http://example.test")],
        scripts: ScriptsV2 {
            pre_request: Some("pre".into()),
            post_response: Some("post".into()),
        },
        execution: ExecutionV2 {
            timeout_ms: 5000,
            network: Some(RequestNetwork {
                follow_redirects: Some(false),
                max_redirects: Some(0),
                retry_max_attempts: Some(2),
                proxy_mode: Some(RequestProxyMode::Direct),
                ..RequestNetwork::default()
            }),
        },
        extension: ProtocolExtensionV2::Http(http_extension()),
    }
}

fn sample_request() -> RequestDefinitionV2 {
    RequestDefinitionV2 {
        id: RequestId(REQ_ID.into()),
        revision: REV.into(),
        name: Some("Get user".into()),
        description: Some("Description text".into()),
        metadata: MetadataV2 {
            tags: vec!["users".into(), "v2".into()],
            source: Some(ImportSource::new(
                ImportFormat::Openapi,
                "openapi:POST /users/{id}",
            )),
            operation_key: Some("POST /users/{id}".into()),
            created_at: Some("2026-12-24T00:00:00Z".into()),
            updated_at: Some("2026-12-24T01:00:00Z".into()),
            updated_by: Some(UpdatedByV2::Agent),
        },
        content: sample_content(),
    }
}

fn minimal_request() -> RequestDefinitionV2 {
    RequestDefinitionV2 {
        id: RequestId(REQ_ID.into()),
        revision: REV.into(),
        name: None,
        description: None,
        metadata: MetadataV2::default(),
        content: RequestContentV2 {
            protocol: ProtocolType::Http,
            auth: None,
            variables: vec![],
            scripts: ScriptsV2::default(),
            execution: ExecutionV2::default(),
            extension: ProtocolExtensionV2::Http(HttpExtensionV2 {
                method: "GET".into(),
                url: "http://example.test/ok".into(),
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
            }),
        },
    }
}

fn top_level_keys(raw: &str) -> Vec<String> {
    let value: Value = serde_yaml_ng::from_str(raw).unwrap();
    value
        .as_mapping()
        .unwrap()
        .keys()
        .map(|key| key.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn request_file_v2_roundtrips_with_full_envelope_shape() {
    let request = sample_request();
    let yaml = serialize_request_file_v2(&request).unwrap();
    assert!(yaml.contains("formatVersion: 2"));
    assert!(yaml.contains("protocol: http"));
    assert!(yaml.contains("extension:"));
    assert!(yaml.contains("kind: http"));
    assert!(yaml.contains("auth:"));
    assert!(yaml.contains("mode: config"));
    assert!(yaml.contains(&format!("ref: {AUTH_ID}")));
    assert!(yaml.contains("scripts:"));
    assert!(yaml.contains("preRequest: pre"));
    assert!(yaml.contains("postResponse: post"));
    assert!(yaml.contains("execution:"));
    assert!(yaml.contains("timeoutMs: 5000"));
    assert!(yaml.contains("metadata:"));
    assert!(yaml.contains("source:"));
    assert!(yaml.contains("kind: openapi"));
    assert!(yaml.contains("operationKey: POST /users/{id}"));
    assert!(yaml.contains("updatedBy: agent"));
    assert!(!yaml.lines().any(|line| line.starts_with("method:")));
    let parsed = parse_request_file_v2(&yaml).unwrap();
    assert_eq!(parsed, request);
    assert_eq!(serialize_request_file_v2(&parsed).unwrap(), yaml);
    let keys = top_level_keys(&yaml);
    assert_eq!(
        &keys[..7],
        [
            "formatVersion",
            "id",
            "revision",
            "name",
            "description",
            "protocol",
            "auth"
        ]
    );
}

#[test]
fn request_file_v2_omits_optional_fields_and_preserves_auth_presence() {
    let yaml = serialize_request_file_v2(&minimal_request()).unwrap();
    assert!(!yaml.contains("name:"));
    assert!(!yaml.contains("description:"));
    assert!(!yaml.contains("auth:"));
    assert!(!yaml.contains("variables:"));
    assert!(!yaml.contains("scripts:"));
    assert!(!yaml.contains("metadata:"));
    assert!(!yaml.contains("network:"));
    assert!(yaml.contains("execution:"));
    assert!(yaml.contains("timeoutMs: 30000"));
    assert_eq!(parse_request_file_v2(&yaml).unwrap(), minimal_request());

    let mut explicit_none = minimal_request();
    explicit_none.content.auth = Some(apix_core::domain::AuthEnvelopeV2 {
        mode: Some(AuthMode::None),
        reference: None,
    });
    let yaml = serialize_request_file_v2(&explicit_none).unwrap();
    assert!(yaml.contains("mode: none"));
    assert_eq!(parse_request_file_v2(&yaml).unwrap(), explicit_none);

    let mut empty_ref = minimal_request();
    empty_ref.content.auth = Some(apix_core::domain::AuthEnvelopeV2 {
        mode: None,
        reference: Some(String::new()),
    });
    let yaml = serialize_request_file_v2(&empty_ref).unwrap();
    assert!(yaml.contains("ref: ''"));
    assert_eq!(parse_request_file_v2(&yaml).unwrap(), empty_ref);
}

#[test]
fn request_file_v2_rejects_unknown_fields_and_invalid_protocols() {
    let base = "formatVersion: 2\nid: req-0123456789abcdef0123456789abcdef\nrevision: rev-0123456789abcdef0123456789abcdef\nprotocol: http\nextension:\n  kind: http\n  method: GET\n  url: http://example.test/ok\n  query: []\n  headers: []\n  body: ''\n";
    assert!(parse_request_file_v2(base).is_ok());

    let unknown_top = format!("{base}extra: true\n");
    assert_eq!(
        parse_request_file_v2(&unknown_top).unwrap_err().code,
        "STORAGE_ERROR"
    );

    let unknown_extension = base.replace("  body: ''\n", "  body: ''\n  extra: 1\n");
    assert_eq!(
        parse_request_file_v2(&unknown_extension).unwrap_err().code,
        "STORAGE_ERROR"
    );

    let unknown_auth = base.replace(
        "protocol: http\n",
        "protocol: http\nauth:\n  mode: none\n  extra: 1\n",
    );
    assert_eq!(
        parse_request_file_v2(&unknown_auth).unwrap_err().code,
        "STORAGE_ERROR"
    );

    let missing_kind = base.replace("  kind: http\n", "");
    assert_eq!(
        parse_request_file_v2(&missing_kind).unwrap_err().code,
        "STORAGE_ERROR"
    );

    let unsupported_kind = base.replace("  kind: http\n", "  kind: websocket\n");
    assert_eq!(
        parse_request_file_v2(&unsupported_kind).unwrap_err().code,
        "STORAGE_ERROR"
    );

    let mismatch = base.replace("protocol: http", "protocol: websocket");
    let error = parse_request_file_v2(&mismatch).unwrap_err();
    assert_eq!(error.code, "STORAGE_ERROR");
    assert!(error
        .field_errors
        .iter()
        .any(|issue| issue.field == "protocol"));

    let missing_extension = base.replace(
        "extension:\n  kind: http\n  method: GET\n  url: http://example.test/ok\n  query: []\n  headers: []\n  body: ''\n",
        "",
    );
    assert_eq!(
        parse_request_file_v2(&missing_extension).unwrap_err().code,
        "STORAGE_ERROR"
    );

    let wrong_version = base.replace("formatVersion: 2", "formatVersion: 1");
    assert_eq!(
        parse_request_file_v2(&wrong_version).unwrap_err().code,
        "UNSUPPORTED_FORMAT"
    );

    let bad_timeout = base.replace(
        "protocol: http\n",
        "protocol: http\nexecution:\n  timeoutMs: 0\n",
    );
    let error = parse_request_file_v2(&bad_timeout).unwrap_err();
    assert_eq!(error.code, "STORAGE_ERROR");
    assert!(error
        .field_errors
        .iter()
        .any(|issue| issue.field == "execution.timeoutMs"));
}

#[test]
fn saved_example_file_v2_roundtrips_and_request_content_excludes_envelope_metadata() {
    let example = SavedExampleV2 {
        id: EX_ID.into(),
        request_id: REQ_ID.into(),
        revision: REV.into(),
        order: 1,
        name: "Success".into(),
        request: sample_content(),
        response: Some(SavedExampleResponse {
            status: 200,
            headers: vec![SavedResponseHeader {
                key: "Content-Type".into(),
                value: "application/json".into(),
            }],
            body: "{\"ok\":true}".into(),
            body_truncated: false,
            body_invalid_utf8: false,
            body_bytes: 11,
            duration_ms: Some(9),
        }),
    };
    let yaml = serialize_saved_example_file_v2(&example).unwrap();
    let value: Value = serde_yaml_ng::from_str(&yaml).unwrap();
    let request_keys: Vec<String> = value["request"]
        .as_mapping()
        .unwrap()
        .keys()
        .map(|key| key.as_str().unwrap().to_owned())
        .collect();
    for forbidden in ["id", "revision", "name", "metadata", "description"] {
        assert!(!request_keys.iter().any(|key| key == forbidden));
    }
    assert!(request_keys.contains(&"protocol".to_owned()));
    assert!(request_keys.contains(&"auth".to_owned()));
    assert!(request_keys.contains(&"extension".to_owned()));
    assert!(yaml.contains("response:"));
    assert!(yaml.contains("status: 200"));
    let parsed = parse_saved_example_file_v2(&yaml, REQ_ID, EX_ID).unwrap();
    assert_eq!(parsed, example);
    assert_eq!(serialize_saved_example_file_v2(&parsed).unwrap(), yaml);

    let with_metadata = yaml.replace("request:\n", "request:\n  metadata: {}\n");
    assert_eq!(
        parse_saved_example_file_v2(&with_metadata, REQ_ID, EX_ID)
            .unwrap_err()
            .code,
        "STORAGE_ERROR"
    );
    let wrong_id = yaml.replace(EX_ID, "ex-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
    assert_eq!(
        parse_saved_example_file_v2(&wrong_id, REQ_ID, EX_ID)
            .unwrap_err()
            .code,
        "STORAGE_ERROR"
    );
    let wrong_request = yaml.replace(REQ_ID, "req-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
    assert_eq!(
        parse_saved_example_file_v2(&wrong_request, REQ_ID, EX_ID)
            .unwrap_err()
            .code,
        "STORAGE_ERROR"
    );
    let wrong_version = yaml.replacen("formatVersion: 2", "formatVersion: 1", 1);
    assert_eq!(
        parse_saved_example_file_v2(&wrong_version, REQ_ID, EX_ID)
            .unwrap_err()
            .code,
        "UNSUPPORTED_FORMAT"
    );

    let mut invalid = example;
    invalid.order = 0;
    invalid.response.as_mut().unwrap().status = 99;
    let yaml = serialize_saved_example_file_v2(&invalid).unwrap();
    let error = parse_saved_example_file_v2(&yaml, REQ_ID, EX_ID).unwrap_err();
    assert_eq!(error.code, "STORAGE_ERROR");
    assert!(error
        .field_errors
        .iter()
        .any(|issue| issue.field == "order"));
    assert!(error
        .field_errors
        .iter()
        .any(|issue| issue.field == "response.status"));
}

#[test]
fn collection_file_v2_roundtrips_strictly_and_rejects_legacy_shape() {
    let collection = CollectionV2 {
        id: COL_ID.into(),
        name: "Users".into(),
        revision: REV.into(),
        auth_mode: AuthMode::Config,
        auth_ref: Some(AUTH_ID.into()),
        nodes: vec![
            CollectionNode::Folder {
                id: FOLDER_ID.into(),
                name: "Auth".into(),
                auth_mode: AuthMode::None,
                auth_ref: None,
                children: vec![CollectionNode::Request {
                    request_id: REQ_ID.into(),
                }],
            },
            CollectionNode::Request {
                request_id: "req-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into(),
            },
        ],
    };
    let yaml = serialize_collection_file_v2(&collection).unwrap();
    assert!(yaml.contains("formatVersion: 2"));
    assert!(yaml.contains("revision:"));
    assert!(yaml.contains("nodes:"));
    let parsed = parse_collection_file_v2(&yaml, COL_ID).unwrap();
    assert_eq!(parsed, collection);
    assert_eq!(serialize_collection_file_v2(&parsed).unwrap(), yaml);

    let legacy =
        format!("formatVersion: 2\nid: {COL_ID}\nname: Users\nrequestIds:\n  - {REQ_ID}\n");
    assert_eq!(
        parse_collection_file_v2(&legacy, COL_ID).unwrap_err().code,
        "STORAGE_ERROR"
    );
    let unknown = format!("{yaml}extra: true\n");
    assert_eq!(
        parse_collection_file_v2(&unknown, COL_ID).unwrap_err().code,
        "STORAGE_ERROR"
    );
    let wrong_id =
        parse_collection_file_v2(&yaml, "col-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap_err();
    assert_eq!(wrong_id.code, "STORAGE_ERROR");
    let wrong_version = yaml.replacen("formatVersion: 2", "formatVersion: 1", 1);
    assert_eq!(
        parse_collection_file_v2(&wrong_version, COL_ID)
            .unwrap_err()
            .code,
        "UNSUPPORTED_FORMAT"
    );
    let missing_revision = yaml.replace("revision: rev-0123456789abcdef0123456789abcdef\n", "");
    assert_eq!(
        parse_collection_file_v2(&missing_revision, COL_ID)
            .unwrap_err()
            .code,
        "STORAGE_ERROR"
    );
    let bad_folder_name = yaml.replace("name: Auth", "name: ' Auth '");
    let error = parse_collection_file_v2(&bad_folder_name, COL_ID).unwrap_err();
    assert_eq!(error.code, "STORAGE_ERROR");
    assert!(error
        .field_errors
        .iter()
        .any(|issue| issue.field.ends_with(".name")));
    let typed = CollectionFileV2::parse(&yaml).unwrap();
    assert_eq!(typed.format_version, 2);
    assert!(parse_collection_file_v2(
        &yaml.replace(
            "kind: request\n    requestId:",
            "kind: unknown\n    requestId:"
        ),
        COL_ID
    )
    .is_err());
}

#[test]
fn workspace_file_v2_roundtrips_optional_presence_and_validates_references() {
    let workspace = WorkspaceFileV2 {
        format_version: 2,
        id: "ws-0123456789abcdef0123456789abcdef".into(),
        name: "Workspace".into(),
        collections: vec![COL_ID.into()],
        environments: Some(vec![ENV_ID.into()]),
        active_environment: Some(ENV_ID.into()),
        auth_configs: Some(vec![AUTH_ID.into()]),
    };
    let yaml = workspace.to_yaml().unwrap();
    let parsed = WorkspaceFileV2::parse(&yaml)
        .unwrap()
        .into_validated()
        .unwrap();
    assert_eq!(parsed.id, workspace.id);
    assert_eq!(parsed.environments, workspace.environments);
    assert_eq!(parsed.active_environment, workspace.active_environment);
    assert_eq!(parsed.auth_configs, workspace.auth_configs);

    let mut minimal = workspace.clone();
    minimal.environments = None;
    minimal.active_environment = None;
    minimal.auth_configs = None;
    let yaml = minimal.to_yaml().unwrap();
    assert!(!yaml.contains("environments:"));
    assert!(!yaml.contains("activeEnvironment:"));
    assert!(!yaml.contains("authConfigs:"));
    assert_eq!(
        WorkspaceFileV2::parse(&yaml)
            .unwrap()
            .into_validated()
            .unwrap()
            .id,
        minimal.id
    );

    let mut explicit_empty = minimal;
    explicit_empty.environments = Some(vec![]);
    let yaml = explicit_empty.to_yaml().unwrap();
    assert!(yaml.contains("environments: []"));
    assert_eq!(
        WorkspaceFileV2::parse(&yaml).unwrap().environments,
        Some(vec![])
    );

    let mut invalid = workspace.clone();
    invalid.id = "bad id".into();
    invalid.name = " name ".into();
    invalid.collections = vec![COL_ID.into(), COL_ID.into(), "bad".into()];
    invalid.environments = Some(vec![ENV_ID.into(), ENV_ID.into()]);
    invalid.active_environment = Some("env-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into());
    invalid.auth_configs = Some(vec!["auth-bad".into(), "auth-bad".into()]);
    let issues = invalid.validate();
    let fields: Vec<String> = issues.iter().map(|issue| issue.field.clone()).collect();
    assert!(fields.contains(&"id".to_string()));
    assert!(fields.contains(&"name".to_string()));
    assert!(fields.contains(&"collections[1]".to_string()));
    assert!(fields.contains(&"activeEnvironment".to_string()));
    assert!(fields.contains(&"environments[1]".to_string()));
    assert!(fields.contains(&"authConfigs[0]".to_string()));
    assert_eq!(
        WorkspaceFileV2::parse(
            &workspace
                .to_yaml()
                .unwrap()
                .replace("formatVersion: 2", "formatVersion: 1")
        )
        .unwrap()
        .into_validated()
        .unwrap_err()
        .code,
        "UNSUPPORTED_FORMAT"
    );
    assert_eq!(
        WorkspaceFileV2::parse(&format!("{}extra: 1\n", workspace.to_yaml().unwrap()))
            .unwrap_err()
            .code,
        "STORAGE_ERROR"
    );
}

#[test]
fn environment_auth_globals_variables_and_network_files_roundtrip_as_v2() {
    let env_id = EnvironmentId(ENV_ID.into());
    let secret_ref = build_secret_ref(&env_id, "api_token").unwrap();
    let environment = Environment {
        id: env_id,
        name: "Staging".into(),
        revision: REV.into(),
        variables: vec![
            EnvironmentVariable::plain("host", "staging.local", true),
            EnvironmentVariable::secret("api_token", secret_ref, true),
        ],
    };
    let yaml = serialize_environment_file_v2(&environment).unwrap();
    assert!(yaml.contains("formatVersion: 2"));
    assert!(yaml.contains("valueKind: secret"));
    assert!(!yaml.contains("value: staging.local\n      secretRef"));
    let parsed = parse_environment_file_v2(&yaml, ENV_ID).unwrap();
    assert_eq!(parsed, environment);
    let value: Value = serde_yaml_ng::from_str(&yaml).unwrap();
    assert!(value["variables"][1]
        .as_mapping()
        .unwrap()
        .get("value")
        .is_none());
    let wrong_version = yaml.replacen("formatVersion: 2", "formatVersion: 1", 1);
    assert_eq!(
        parse_environment_file_v2(&wrong_version, ENV_ID)
            .unwrap_err()
            .code,
        "UNSUPPORTED_FORMAT"
    );
    let mut leaked_value: Value = serde_yaml_ng::from_str(&yaml).unwrap();
    leaked_value["variables"][1]
        .as_mapping_mut()
        .unwrap()
        .insert(
            Value::String("value".into()),
            Value::String("leaked".into()),
        );
    let leaked = serde_yaml_ng::to_string(&leaked_value).unwrap();
    assert!(leaked.contains("value: leaked"));
    assert_eq!(
        parse_environment_file_v2(&leaked, ENV_ID).unwrap_err().code,
        "STORAGE_ERROR"
    );

    let auth_id = AuthId(AUTH_ID.into());
    let config = AuthConfig {
        id: auth_id.clone(),
        name: "Bearer".into(),
        revision: REV.into(),
        params: AuthParams::Bearer {
            token_secret_ref: auth_secret_ref(&auth_id, AuthType::Bearer),
        },
    };
    let yaml = serialize_auth_config_file_v2(&config).unwrap();
    assert!(yaml.contains("formatVersion: 2"));
    assert!(yaml.contains("tokenSecretRef: keychain://apix-rust/auth/"));
    assert!(!yaml.contains("Bearer plaintext"));
    assert_eq!(parse_auth_config_file_v2(&yaml).unwrap(), config);
    let wrong_version = yaml.replacen("formatVersion: 2", "formatVersion: 1", 1);
    assert_eq!(
        parse_auth_config_file_v2(&wrong_version).unwrap_err().code,
        "UNSUPPORTED_FORMAT"
    );
    assert_eq!(
        parse_auth_config_file_v2(&format!("{yaml}token: leaked\n"))
            .unwrap_err()
            .code,
        "STORAGE_ERROR"
    );

    let globals = PlainVariableScope {
        variables: vec![KeyValue::enabled("base", "http://example.test")],
        revision: Some(REV.into()),
    };
    let yaml = serialize_globals_file_v2(&globals).unwrap();
    assert!(yaml.contains("formatVersion: 2"));
    assert_eq!(parse_globals_file_v2(&yaml).unwrap(), globals);
    assert_eq!(
        parse_globals_file_v2(&yaml.replacen("formatVersion: 2", "formatVersion: 1", 1))
            .unwrap_err()
            .code,
        "STORAGE_ERROR"
    );

    let collection_scope = PlainVariableScope {
        variables: vec![KeyValue::enabled("token", "v")],
        revision: Some(REV.into()),
    };
    let yaml = serialize_collection_variables_file_v2(COL_ID, &collection_scope).unwrap();
    assert!(yaml.contains("formatVersion: 2"));
    assert!(yaml.contains(&format!("collectionId: {COL_ID}")));
    assert_eq!(
        parse_collection_variables_file_v2(&yaml, COL_ID).unwrap(),
        collection_scope
    );
    assert_eq!(
        parse_collection_variables_file_v2(&yaml, "col-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
            .unwrap_err()
            .code,
        "STORAGE_ERROR"
    );

    let network = NetworkScope {
        settings: NetworkSettings::default(),
        revision: Some(REV.into()),
    };
    let yaml = serialize_network_file_v2(&network).unwrap();
    assert!(yaml.contains("formatVersion: 2"));
    assert!(yaml.contains("settings:"));
    assert_eq!(parse_network_file_v2(&yaml).unwrap(), network);
    assert_eq!(
        parse_network_file_v2(&yaml.replacen("formatVersion: 2", "formatVersion: 1", 1))
            .unwrap_err()
            .code,
        "STORAGE_ERROR"
    );
    assert_eq!(
        parse_network_file_v2(&format!("{yaml}extra: true\n"))
            .unwrap_err()
            .code,
        "STORAGE_ERROR"
    );
}

#[test]
fn type_level_request_file_roundtrip_matches_public_helpers() {
    let request = sample_request();
    let direct = RequestFileV2::from_domain(&request);
    let yaml = direct.to_yaml().unwrap();
    assert_eq!(yaml, serialize_request_file_v2(&request).unwrap());
    let reparsed = RequestFileV2::parse(&yaml).unwrap().into_domain().unwrap();
    assert_eq!(reparsed, request);

    let example = SavedExampleV2 {
        id: EX_ID.into(),
        request_id: REQ_ID.into(),
        revision: REV.into(),
        order: 1,
        name: "Case".into(),
        request: sample_content(),
        response: None,
    };
    let yaml = SavedExampleFileV2::from_domain(&example).to_yaml().unwrap();
    assert_eq!(yaml, serialize_saved_example_file_v2(&example).unwrap());
    let parsed = SavedExampleFileV2::parse(&yaml)
        .unwrap()
        .into_domain(REQ_ID, EX_ID)
        .unwrap();
    assert_eq!(parsed, example);
}
