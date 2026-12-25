//! V0.2-001 S2 endpoint layer integration tests: strict file round-trip, endpoint CRUD with
//! tree-level optimistic locking, inheritance resolution and loader tolerance/rejection rules.

use std::fs;
use std::path::Path;

use apix_adapters::workspace::v2::{
    parse_endpoint_file_v2, parse_endpoint_tree_file_v2, serialize_collection_variables_file_v2,
    serialize_endpoint_file_v2, serialize_endpoint_tree_file_v2, serialize_globals_file_v2,
    serialize_network_file_v2, V2Workspace,
};
use apix_core::domain::{
    is_safe_endpoint_id, is_safe_folder_id, is_safe_revision, AuthEnvelopeV2, AuthMode, BodyKind,
    EffectiveEndpoint, Endpoint, EndpointDraft, EndpointFolder, EndpointId, EndpointMetadataV2,
    EndpointNodeV2, EndpointTreeV2, ExecutionV2, HttpExtensionV2, KeyValue, NetworkScope,
    NetworkSettings, Override, PlainVariableScope, ProtocolExtensionV2, ProtocolType,
    RequestContentV2, RequestNetwork, ScriptSlots, ScriptsV2, UpdatedByV2,
};
use tempfile::TempDir;

const WS_ID: &str = "ws-0123456789abcdef0123456789abcdef";
const COL_ID: &str = "col-0123456789abcdef0123456789abcdef";
const REV: &str = "rev-0123456789abcdef0123456789abcdef";
const AUTH_ID: &str = "auth-0123456789abcdef0123456789abcdef";
const EP_ID: &str = "ep-0123456789abcdef0123456789abcdef";
const EP_B: &str = "ep-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const F1: &str = "fld-11111111111111111111111111111111";
const F2: &str = "fld-22222222222222222222222222222222";

fn write_file(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn write_v2_workspace(root: &Path, collection_extra: &str) {
    write_file(
        root,
        "apix.yaml",
        &format!(
            "formatVersion: 2\nid: {WS_ID}\nname: Endpoint Workspace\ncollections:\n  - {COL_ID}\n"
        ),
    );
    write_file(
        root,
        &format!("collections/{COL_ID}/collection.yaml"),
        &format!(
            "formatVersion: 2\nid: {COL_ID}\nname: API\nrevision: {REV}\nnodes: []\n{collection_extra}"
        ),
    );
}

fn http_extension() -> HttpExtensionV2 {
    HttpExtensionV2 {
        method: "GET".into(),
        url: "{{base}}/users/{id}".into(),
        query: vec![],
        headers: vec![KeyValue::enabled("Accept", "application/json")],
        body_kind: BodyKind::None,
        body: String::new(),
        form_fields: vec![],
        path_params: vec![KeyValue::enabled("id", "42")],
        multipart_fields: vec![],
        body_file_name: None,
        graphql_variables: String::new(),
        graphql_operation_name: None,
    }
}

fn base_content() -> RequestContentV2 {
    RequestContentV2 {
        protocol: ProtocolType::Http,
        auth: None,
        variables: vec![],
        scripts: ScriptsV2::default(),
        execution: ExecutionV2::default(),
        extension: ProtocolExtensionV2::Http(http_extension()),
    }
}

fn rich_endpoint() -> Endpoint {
    Endpoint {
        id: EndpointId(EP_ID.into()),
        revision: REV.into(),
        name: "Get user".into(),
        protocol: ProtocolType::Http,
        path: "/users/{id}".into(),
        params: vec![KeyValue::enabled("id", "42")],
        operation: RequestContentV2 {
            auth: Some(AuthEnvelopeV2 {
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
                    retry_max_attempts: Some(2),
                    ..RequestNetwork::default()
                }),
            },
            ..base_content()
        },
        description: Some("Fetch a user".into()),
        tags: vec!["users".into(), "v2".into()],
        metadata: EndpointMetadataV2 {
            source: None,
            operation_key: Some("openapi:GET /users/{id}".into()),
            created_at: Some("2026-12-24T00:00:00Z".into()),
            updated_at: None,
            updated_by: Some(UpdatedByV2::User),
        },
    }
}

fn minimal_endpoint() -> Endpoint {
    Endpoint {
        id: EndpointId(EP_ID.into()),
        revision: REV.into(),
        name: "Ping".into(),
        protocol: ProtocolType::Http,
        path: "/ping".into(),
        params: vec![],
        operation: base_content(),
        description: None,
        tags: vec![],
        metadata: EndpointMetadataV2::default(),
    }
}

fn draft(name: &str) -> EndpointDraft {
    EndpointDraft {
        name: name.into(),
        protocol: ProtocolType::Http,
        path: "/users".into(),
        params: vec![KeyValue::enabled("id", "1")],
        operation: base_content(),
        description: Some("Draft description".into()),
        tags: vec!["tag".into()],
        metadata: EndpointMetadataV2::default(),
    }
}

fn assert_storage_error(result: Result<impl std::fmt::Debug, apix_core::domain::AppError>) {
    assert_eq!(result.unwrap_err().code, "STORAGE_ERROR");
}

#[test]
fn endpoint_file_v2_roundtrips_strictly_and_omits_optional_fields() {
    let endpoint = rich_endpoint();
    let yaml = serialize_endpoint_file_v2(&endpoint).unwrap();
    assert!(yaml.contains("formatVersion: 2"));
    assert!(yaml.contains(&format!("id: {EP_ID}")));
    assert!(yaml.contains("path: /users/{id}"));
    assert!(yaml.contains("tags:"));
    assert!(yaml.contains("operation:"));
    let parsed = parse_endpoint_file_v2(&yaml).unwrap();
    assert_eq!(parsed, endpoint);
    assert_eq!(serialize_endpoint_file_v2(&parsed).unwrap(), yaml);

    let minimal = minimal_endpoint();
    let minimal_yaml = serialize_endpoint_file_v2(&minimal).unwrap();
    for omitted in ["description:", "tags:", "metadata:", "params:"] {
        assert!(!minimal_yaml.contains(omitted), "unexpected {omitted}");
    }
    let parsed_minimal = parse_endpoint_file_v2(&minimal_yaml).unwrap();
    assert_eq!(parsed_minimal, minimal);
    assert_eq!(
        serialize_endpoint_file_v2(&parsed_minimal).unwrap(),
        minimal_yaml
    );

    assert_eq!(
        parse_endpoint_file_v2(&format!("{yaml}extra: true\n"))
            .unwrap_err()
            .code,
        "STORAGE_ERROR"
    );
    assert_eq!(
        parse_endpoint_file_v2(&yaml.replacen("formatVersion: 2", "formatVersion: 1", 1))
            .unwrap_err()
            .code,
        "UNSUPPORTED_FORMAT"
    );
    let wrong_id = yaml.replace(EP_ID, "req-0123456789abcdef0123456789abcdef");
    assert_storage_error(parse_endpoint_file_v2(&wrong_id));
    let protocol_mismatch = yaml.replacen("protocol: http", "protocol: grpc", 1);
    assert_storage_error(parse_endpoint_file_v2(&protocol_mismatch));
    let metadata_tags = yaml.replacen("metadata:\n", "metadata:\n  tags:\n    - duplicate\n", 1);
    assert_storage_error(parse_endpoint_file_v2(&metadata_tags));
    let bad_name = yaml.replacen("name: Get user", "name: ' Get user '", 1);
    assert_storage_error(parse_endpoint_file_v2(&bad_name));
}

#[test]
fn endpoint_tree_file_v2_roundtrips_three_state_overrides() {
    let mut inner = EndpointFolder::new(F2.into(), "Inner".into());
    inner.variables = Override::Set(vec![KeyValue::enabled("token", "v")]);
    inner.scripts = Override::Set(ScriptSlots {
        pre_request: Override::Set("pre".into()),
        post_response: Override::Clear,
    });
    inner.network = Override::Set(RequestNetwork {
        max_redirects: Some(2),
        ..RequestNetwork::default()
    });
    inner.children.push(EndpointNodeV2::Endpoint {
        endpoint_id: EP_ID.into(),
    });

    let mut inherit_only = EndpointFolder::new(
        "fld-33333333333333333333333333333333".into(),
        "Inherit Only".into(),
    );
    inherit_only.timeout_ms = Override::Clear;

    let mut outer = EndpointFolder::new(F1.into(), "Outer".into());
    outer.auth_mode = AuthMode::Config;
    outer.auth_ref = Some(AUTH_ID.into());
    outer.variables = Override::Clear;
    outer.scripts = Override::Clear;
    outer.network = Override::Clear;
    outer.timeout_ms = Override::Set(4500);
    outer.children.push(EndpointNodeV2::Folder(inner.clone()));
    outer.children.push(EndpointNodeV2::Folder(inherit_only));

    let tree = EndpointTreeV2 {
        collection_id: COL_ID.into(),
        revision: REV.into(),
        nodes: vec![
            EndpointNodeV2::Folder(outer),
            EndpointNodeV2::Endpoint {
                endpoint_id: EP_B.into(),
            },
        ],
    };
    let yaml = serialize_endpoint_tree_file_v2(&tree).unwrap();
    assert!(yaml.contains("formatVersion: 2"));
    assert!(yaml.contains(&format!("collectionId: {COL_ID}")));
    assert!(yaml.contains("variables: null"));
    assert!(yaml.contains("scripts: null"));
    assert!(yaml.contains("network: null"));
    assert!(yaml.contains("timeoutMs: 4500"));
    assert!(yaml.contains("timeoutMs: null"));
    assert!(yaml.contains("authMode: config"));
    let parsed = parse_endpoint_tree_file_v2(&yaml, COL_ID).unwrap();
    assert_eq!(parsed, tree);
    assert_eq!(serialize_endpoint_tree_file_v2(&parsed).unwrap(), yaml);

    assert_storage_error(parse_endpoint_tree_file_v2(
        &yaml,
        "col-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    ));
    assert_eq!(
        parse_endpoint_tree_file_v2(
            &yaml.replacen("formatVersion: 2", "formatVersion: 1", 1),
            COL_ID
        )
        .unwrap_err()
        .code,
        "UNSUPPORTED_FORMAT"
    );
    assert_storage_error(parse_endpoint_tree_file_v2(
        &format!("{yaml}extra: true\n"),
        COL_ID,
    ));
    let unknown_folder_field =
        yaml.replacen("timeoutMs: 4500", "timeoutMs: 4500\n    unknown: 1", 1);
    assert_storage_error(parse_endpoint_tree_file_v2(&unknown_folder_field, COL_ID));
    let bad_timeout = yaml.replacen("timeoutMs: 4500", "timeoutMs: 0", 1);
    let error = parse_endpoint_tree_file_v2(&bad_timeout, COL_ID).unwrap_err();
    assert_eq!(error.code, "STORAGE_ERROR");
    assert!(error
        .field_errors
        .iter()
        .any(|issue| issue.field == "nodes[0].timeoutMs"));
    let duplicate_endpoint = yaml.replacen(
        &format!("endpointId: {EP_ID}"),
        &format!("endpointId: {EP_B}"),
        1,
    );
    assert_storage_error(parse_endpoint_tree_file_v2(&duplicate_endpoint, COL_ID));
    let bad_endpoint_id = yaml.replacen(&format!("endpointId: {EP_ID}"), "endpointId: req-x", 1);
    assert_storage_error(parse_endpoint_tree_file_v2(&bad_endpoint_id, COL_ID));
}

#[test]
fn endpoint_crud_loop_uses_stable_ids_revisions_and_tree_lock() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    write_v2_workspace(root, "");
    let workspace = V2Workspace::open(root).unwrap();

    assert!(workspace.load_endpoint_tree(COL_ID).unwrap().is_none());
    assert!(workspace.list_endpoints(COL_ID).unwrap().is_empty());

    let created = workspace
        .create_endpoint(COL_ID, None, None, draft("Create user"), None)
        .unwrap();
    assert!(is_safe_endpoint_id(&created.id.0));
    assert!(is_safe_revision(&created.revision));
    assert_eq!(created.name, "Create user");
    let endpoint_file = root
        .join("collections")
        .join(COL_ID)
        .join("endpoints")
        .join(format!("{}.yaml", created.id.0));
    assert!(endpoint_file.is_file());
    let tree_after_create = workspace.load_endpoint_tree(COL_ID).unwrap().unwrap();
    assert!(is_safe_revision(&tree_after_create.revision));
    assert_eq!(
        workspace.load_endpoint(COL_ID, &created.id.0).unwrap(),
        created
    );
    assert_eq!(
        workspace.list_endpoints(COL_ID).unwrap(),
        vec![created.clone()]
    );

    let stale_tree = workspace
        .create_endpoint(COL_ID, None, None, draft("Stale"), None)
        .unwrap_err();
    assert_eq!(stale_tree.code, "SAVE_CONFLICT");
    assert_eq!(
        stale_tree
            .details
            .get("currentRevision")
            .map(String::as_str),
        Some(tree_after_create.revision.as_str())
    );
    assert_eq!(workspace.list_endpoints(COL_ID).unwrap().len(), 1);

    let tree_rev = tree_after_create.revision.clone();
    let folder = workspace
        .create_endpoint_folder(COL_ID, None, None, "Admin", Some(&tree_rev))
        .unwrap();
    assert!(is_safe_folder_id(&folder.id));
    let tree_after_folder = workspace.load_endpoint_tree(COL_ID).unwrap().unwrap();
    assert_ne!(tree_after_folder.revision, tree_rev);

    let nested = workspace
        .create_endpoint(
            COL_ID,
            Some(&folder.id),
            Some(0),
            draft("Nested"),
            Some(&tree_after_folder.revision),
        )
        .unwrap();
    let tree_after_nested = workspace.load_endpoint_tree(COL_ID).unwrap().unwrap();
    let nested_inside = nested.id.0.clone();
    let found_nested = tree_after_nested.nodes.iter().any(|node| match node {
        EndpointNodeV2::Folder(root_folder) => root_folder.children.iter().any(|child| {
            matches!(child, EndpointNodeV2::Endpoint { endpoint_id } if *endpoint_id == nested_inside)
        }),
        EndpointNodeV2::Endpoint { .. } => false,
    });
    assert!(found_nested);
    assert_eq!(workspace.list_endpoints(COL_ID).unwrap().len(), 2);

    let mut edited = created.clone();
    edited.name = "Create user v2".into();
    edited.path = "/users/v2".into();
    let tree_rev = tree_after_nested.revision.clone();
    let wrong_endpoint_rev = workspace
        .update_endpoint(
            COL_ID,
            &edited,
            "rev-00000000000000000000000000000000",
            &tree_rev,
        )
        .unwrap_err();
    assert_eq!(wrong_endpoint_rev.code, "SAVE_CONFLICT");
    assert_eq!(
        wrong_endpoint_rev
            .details
            .get("currentRevision")
            .map(String::as_str),
        Some(created.revision.as_str())
    );
    let wrong_tree_rev = workspace
        .update_endpoint(
            COL_ID,
            &edited,
            &created.revision,
            "rev-00000000000000000000000000000000",
        )
        .unwrap_err();
    assert_eq!(wrong_tree_rev.code, "SAVE_CONFLICT");

    let updated = workspace
        .update_endpoint(COL_ID, &edited, &created.revision, &tree_rev)
        .unwrap();
    assert_ne!(updated.revision, created.revision);
    assert!(is_safe_revision(&updated.revision));
    assert_eq!(updated.name, "Create user v2");
    assert_eq!(
        workspace.load_endpoint(COL_ID, &created.id.0).unwrap(),
        updated
    );
    let tree_after_update = workspace.load_endpoint_tree(COL_ID).unwrap().unwrap();
    assert_ne!(tree_after_update.revision, tree_rev);
    let stale_update = workspace
        .update_endpoint(COL_ID, &edited, &updated.revision, &tree_rev)
        .unwrap_err();
    assert_eq!(stale_update.code, "SAVE_CONFLICT");

    let current_tree = workspace.load_endpoint_tree(COL_ID).unwrap().unwrap();
    let mut changed_folder = apix_core::domain::find_endpoint_folder(&current_tree, &folder.id)
        .unwrap()
        .clone();
    changed_folder.timeout_ms = Override::Set(2500);
    let tree_rev = current_tree.revision;
    let updated_folder = workspace
        .update_endpoint_folder(COL_ID, &changed_folder, &tree_rev)
        .unwrap();
    assert_eq!(updated_folder.timeout_ms, Override::Set(2500));
    let tree_after_folder_update = workspace.load_endpoint_tree(COL_ID).unwrap().unwrap();
    assert_ne!(tree_after_folder_update.revision, tree_rev);
    let resolved = workspace
        .resolve_endpoint_effective(COL_ID, &nested.id.0)
        .unwrap();
    assert_eq!(resolved.execution.timeout_ms, 2500);
    assert_eq!(
        workspace
            .resolve_endpoint_effective(COL_ID, &created.id.0)
            .unwrap()
            .execution
            .timeout_ms,
        30_000
    );

    let tree_rev = tree_after_folder_update.revision.clone();
    let stale_delete = workspace
        .delete_endpoint(
            COL_ID,
            &created.id.0,
            "rev-00000000000000000000000000000000",
        )
        .unwrap_err();
    assert_eq!(stale_delete.code, "SAVE_CONFLICT");
    assert!(endpoint_file.is_file());
    workspace
        .delete_endpoint(COL_ID, &created.id.0, &tree_rev)
        .unwrap();
    assert!(!endpoint_file.exists());
    assert_eq!(workspace.list_endpoints(COL_ID).unwrap().len(), 1);
    let missing = workspace
        .delete_endpoint(
            COL_ID,
            &created.id.0,
            &workspace
                .load_endpoint_tree(COL_ID)
                .unwrap()
                .unwrap()
                .revision,
        )
        .unwrap_err();
    assert_eq!(missing.code, "ENDPOINT_NOT_FOUND");

    let reopened = V2Workspace::open(root).unwrap();
    let persisted = reopened.list_endpoints(COL_ID).unwrap();
    assert_eq!(persisted.len(), 1);
    assert_eq!(persisted[0].id.0, nested.id.0);
}

fn resolved_fixture() -> (TempDir, EffectiveEndpoint) {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    write_v2_workspace(root, &format!("authMode: config\nauthRef: {AUTH_ID}\n"));
    let collection_scope = PlainVariableScope {
        variables: vec![
            KeyValue::enabled("d", "collection"),
            KeyValue::enabled("e", "collection"),
        ],
        revision: Some(REV.into()),
    };
    write_file(
        root,
        &format!("collections/{COL_ID}/variables.yaml"),
        &serialize_collection_variables_file_v2(COL_ID, &collection_scope).unwrap(),
    );
    let global_scope = PlainVariableScope {
        variables: vec![
            KeyValue::enabled("e", "global"),
            KeyValue::enabled("f", "global"),
        ],
        revision: Some(REV.into()),
    };
    write_file(
        root,
        "globals.yaml",
        &serialize_globals_file_v2(&global_scope).unwrap(),
    );
    let settings = NetworkSettings {
        max_redirects: 7,
        ..NetworkSettings::default()
    };
    let network_scope = NetworkScope {
        settings,
        revision: Some(REV.into()),
    };
    write_file(
        root,
        "network.yaml",
        &serialize_network_file_v2(&network_scope).unwrap(),
    );

    let workspace = V2Workspace::open(root).unwrap();
    let folder = workspace
        .create_endpoint_folder(COL_ID, None, None, "Outer", None)
        .unwrap();
    let mut folder_update = folder.clone();
    folder_update.timeout_ms = Override::Set(4000);
    folder_update.variables = Override::Set(vec![KeyValue::enabled("b", "folder")]);
    let tree_rev = workspace
        .load_endpoint_tree(COL_ID)
        .unwrap()
        .unwrap()
        .revision;
    workspace
        .update_endpoint_folder(COL_ID, &folder_update, &tree_rev)
        .unwrap();

    let collection = workspace
        .view()
        .collections
        .iter()
        .find(|collection| collection.id == COL_ID)
        .unwrap();
    assert_eq!(collection.auth_mode, AuthMode::Config);

    let mut content = base_content();
    content.auth = Some(AuthEnvelopeV2 {
        mode: Some(AuthMode::Inherit),
        reference: None,
    });
    content.variables = vec![
        KeyValue::enabled("a", "endpoint"),
        KeyValue::enabled("b", "endpoint"),
    ];
    content.scripts = ScriptsV2 {
        pre_request: Some("endpoint-pre".into()),
        post_response: None,
    };
    content.execution.network = Some(RequestNetwork {
        follow_redirects: Some(false),
        ..RequestNetwork::default()
    });
    let endpoint = workspace
        .create_endpoint(
            COL_ID,
            Some(&folder.id),
            None,
            EndpointDraft {
                name: "Resolved".into(),
                protocol: ProtocolType::Http,
                path: "/resolved".into(),
                params: vec![],
                operation: content,
                description: None,
                tags: vec![],
                metadata: EndpointMetadataV2::default(),
            },
            Some(
                &workspace
                    .load_endpoint_tree(COL_ID)
                    .unwrap()
                    .unwrap()
                    .revision,
            ),
        )
        .unwrap();
    let resolved = workspace
        .resolve_endpoint_effective(COL_ID, &endpoint.id.0)
        .unwrap();
    (temp, resolved)
}

#[test]
fn resolve_endpoint_effective_merges_collection_globals_network_and_folder_overrides() {
    let (_temp, resolved) = resolved_fixture();
    assert_eq!(
        resolved.auth.auth_id.map(|id| id.0),
        Some(AUTH_ID.to_owned())
    );
    assert_eq!(
        resolved.auth.source,
        apix_core::domain::EndpointAuthSource::Collection
    );
    let pairs: Vec<(&str, &str)> = resolved
        .variables
        .iter()
        .map(|row| (row.key.as_str(), row.value.as_str()))
        .collect();
    assert_eq!(
        pairs,
        vec![
            ("a", "endpoint"),
            ("b", "endpoint"),
            ("d", "collection"),
            ("e", "collection"),
            ("f", "global"),
        ]
    );
    assert_eq!(resolved.execution.timeout_ms, 4000);
    assert_eq!(
        resolved.scripts.pre_request.as_deref(),
        Some("endpoint-pre")
    );
    assert_eq!(resolved.scripts.post_response, None);
    assert_eq!(
        resolved
            .execution
            .network
            .as_ref()
            .unwrap()
            .follow_redirects,
        Some(false)
    );
    assert!(!resolved.network_settings.follow_redirects);
    assert_eq!(resolved.network_settings.max_redirects, 7);
}

#[test]
fn endpoint_loader_tolerates_orphans_and_rejects_dangling_or_mismatched_files() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    write_v2_workspace(root, "");
    let workspace = V2Workspace::open(root).unwrap();
    let created = workspace
        .create_endpoint(COL_ID, None, None, draft("Listed"), None)
        .unwrap();

    // Orphan endpoint file (written outside the tree) is tolerated and skipped.
    let orphan = minimal_endpoint();
    let orphan_yaml = serialize_endpoint_file_v2(&orphan).unwrap();
    write_file(
        root,
        &format!("collections/{COL_ID}/endpoints/{EP_ID}.yaml"),
        &orphan_yaml,
    );
    let reopened = V2Workspace::open(root).unwrap();
    let listed = reopened.list_endpoints(COL_ID).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id.0, created.id.0);

    // Dangling reference in the tree is rejected.
    let tree_path = root.join(format!("collections/{COL_ID}/endpoints.yaml"));
    let original_tree = fs::read_to_string(&tree_path).unwrap();
    let tree = reopened.load_endpoint_tree(COL_ID).unwrap().unwrap();
    let mut dangling = tree.clone();
    dangling.nodes.push(EndpointNodeV2::Endpoint {
        endpoint_id: EP_B.into(),
    });
    dangling.revision = "rev-11111111111111111111111111111111".into();
    write_file(
        root,
        &format!("collections/{COL_ID}/endpoints.yaml"),
        &serialize_endpoint_tree_file_v2(&dangling).unwrap(),
    );
    assert_eq!(V2Workspace::open(root).unwrap_err().code, "STORAGE_ERROR");

    // Endpoint file id not matching its filename is rejected.
    write_file(
        root,
        &format!("collections/{COL_ID}/endpoints/{EP_B}.yaml"),
        &serialize_endpoint_file_v2(&Endpoint {
            id: EndpointId(EP_ID.into()),
            ..minimal_endpoint()
        })
        .unwrap(),
    );
    assert_eq!(V2Workspace::open(root).unwrap_err().code, "STORAGE_ERROR");

    fs::write(&tree_path, &original_tree).unwrap();
    assert!(V2Workspace::open(root).is_ok());
}

#[test]
fn endpoint_creation_does_not_add_requests_or_legacy_nodes() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    write_v2_workspace(root, "");
    let workspace = V2Workspace::open(root).unwrap();
    workspace
        .create_endpoint(COL_ID, None, None, draft("Only endpoint"), None)
        .unwrap();
    let reopened = V2Workspace::open(root).unwrap();
    assert!(reopened.view().requests.is_empty());
    assert!(reopened
        .view()
        .collections
        .iter()
        .find(|collection| collection.id == COL_ID)
        .unwrap()
        .nodes
        .is_empty());
    assert!(!root
        .join("collections")
        .join(COL_ID)
        .join("requests")
        .exists());
}

#[test]
fn endpoint_loader_rejects_folder_id_collision_with_legacy_nodes() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    write_file(
        root,
        "apix.yaml",
        &format!(
            "formatVersion: 2\nid: {WS_ID}\nname: Endpoint Workspace\ncollections:\n  - {COL_ID}\n"
        ),
    );
    write_file(
        root,
        &format!("collections/{COL_ID}/collection.yaml"),
        &format!(
            "formatVersion: 2\nid: {COL_ID}\nname: API\nrevision: {REV}\nnodes:\n  - kind: folder\n    id: {F1}\n    name: Legacy\n    children: []\n"
        ),
    );
    write_file(
        root,
        &format!("collections/{COL_ID}/endpoints.yaml"),
        &format!(
            "formatVersion: 2\ncollectionId: {COL_ID}\nrevision: {REV}\nnodes:\n  - kind: folder\n    id: {F1}\n    name: Endpoint Folder\n    children: []\n"
        ),
    );
    assert_eq!(V2Workspace::open(root).unwrap_err().code, "STORAGE_ERROR");
}
