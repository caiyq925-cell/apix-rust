use super::*;

const EP_ID: &str = "ep-0123456789abcdef0123456789abcdef";
const EP_B: &str = "ep-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const REV: &str = "rev-0123456789abcdef0123456789abcdef";
const COL_ID: &str = "col-0123456789abcdef0123456789abcdef";
const F1: &str = "fld-11111111111111111111111111111111";
const F2: &str = "fld-22222222222222222222222222222222";
const AUTH_A: &str = "auth-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const AUTH_B: &str = "auth-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn extension() -> HttpExtensionV2 {
    HttpExtensionV2 {
        method: "GET".into(),
        url: "{{base}}/users".into(),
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
    }
}

fn content() -> RequestContentV2 {
    RequestContentV2 {
        protocol: ProtocolType::Http,
        auth: None,
        variables: vec![],
        scripts: ScriptsV2::default(),
        execution: ExecutionV2::default(),
        extension: ProtocolExtensionV2::Http(extension()),
    }
}

fn endpoint() -> Endpoint {
    Endpoint {
        id: EndpointId(EP_ID.into()),
        revision: REV.into(),
        name: "Get user".into(),
        protocol: ProtocolType::Http,
        path: "/users/{id}".into(),
        params: vec![KeyValue::enabled("id", "42")],
        operation: content(),
        description: Some("Fetch a user".into()),
        tags: vec!["users".into()],
        metadata: EndpointMetadataV2 {
            operation_key: Some("openapi:GET /users/{id}".into()),
            updated_by: Some(UpdatedByV2::User),
            ..EndpointMetadataV2::default()
        },
    }
}

fn folder(id: &str, name: &str) -> EndpointFolder {
    EndpointFolder::new(id.into(), name.into())
}

fn auth_ctx(
    endpoint: &Endpoint,
    folders: &[&EndpointFolder],
    collection: AuthSetting,
) -> EffectiveEndpointAuth {
    let network = NetworkSettings::default();
    let context = EndpointInheritanceContext {
        folder_chain: folders,
        collection_auth: &collection,
        collection_variables: &[],
        global_variables: &[],
        workspace_network: &network,
    };
    resolve_endpoint_effective(endpoint, &context).unwrap().auth
}

#[test]
fn endpoint_id_grammar_is_strict() {
    assert!(is_safe_endpoint_id(EP_ID));
    assert!(!is_safe_endpoint_id("req-0123456789abcdef0123456789abcdef"));
    assert!(!is_safe_endpoint_id("ep-0123456789ABCDEF0123456789abcdef"));
    assert!(!is_safe_endpoint_id("ep-0123456789abcdef0123456789abcde"));
    assert!(!is_safe_endpoint_id("ep-0123456789abcdef0123456789abcdef0"));
    assert!(!is_safe_endpoint_id("ep-"));
}

#[test]
fn endpoint_validation_accepts_valid_and_reports_field_issues() {
    assert!(validate_endpoint_v2(&endpoint()).is_empty());

    let mut bad_id = endpoint();
    bad_id.id = EndpointId("req-0123456789abcdef0123456789abcdef".into());
    assert!(validate_endpoint_v2(&bad_id)
        .iter()
        .any(|issue| issue.field == "id"));

    let mut bad_revision = endpoint();
    bad_revision.revision = "rev-short".into();
    assert!(validate_endpoint_v2(&bad_revision)
        .iter()
        .any(|issue| issue.field == "revision"));

    let mut bad_name = endpoint();
    bad_name.name = " Get user ".into();
    assert!(validate_endpoint_v2(&bad_name)
        .iter()
        .any(|issue| issue.field == "name"));

    let mut protocol_mismatch = endpoint();
    protocol_mismatch.protocol = ProtocolType::Grpc;
    assert!(validate_endpoint_v2(&protocol_mismatch)
        .iter()
        .any(|issue| issue.field == "protocol"));

    let mut bad_path = endpoint();
    bad_path.path = "a".repeat(MAX_URL_BYTES + 1);
    assert!(validate_endpoint_v2(&bad_path)
        .iter()
        .any(|issue| issue.field == "path"));
    bad_path.path = "/users\0".into();
    assert!(validate_endpoint_v2(&bad_path)
        .iter()
        .any(|issue| issue.field == "path"));

    let mut bad_params = endpoint();
    bad_params.params = vec![KeyValue::enabled("bad-key", "v")];
    assert!(validate_endpoint_v2(&bad_params)
        .iter()
        .any(|issue| issue.field == "params[0].key"));
    bad_params.params = vec![KeyValue::enabled(
        "key",
        "v".repeat(MAX_PATH_PARAM_VALUE_BYTES + 1),
    )];
    assert!(validate_endpoint_v2(&bad_params)
        .iter()
        .any(|issue| issue.field == "params[0].value"));

    let mut bad_description = endpoint();
    bad_description.description = Some("d".repeat(MAX_REQUEST_DESCRIPTION_BYTES + 1));
    assert!(validate_endpoint_v2(&bad_description)
        .iter()
        .any(|issue| issue.field == "description"));

    let mut bad_tags = endpoint();
    bad_tags.tags = vec!["users".into(), "users".into()];
    assert!(validate_endpoint_v2(&bad_tags)
        .iter()
        .any(|issue| issue.field == "tags[1]"));
    bad_tags.tags = vec![" bad ".into()];
    assert!(validate_endpoint_v2(&bad_tags)
        .iter()
        .any(|issue| issue.field == "tags[0]"));

    let mut bad_metadata = endpoint();
    bad_metadata.metadata.operation_key = Some("k".repeat(MAX_OPERATION_KEY_BYTES + 1));
    assert!(validate_endpoint_v2(&bad_metadata)
        .iter()
        .any(|issue| issue.field == "metadata.operationKey"));
    bad_metadata.metadata.created_at = Some("not-a-date".into());
    assert!(validate_endpoint_v2(&bad_metadata)
        .iter()
        .any(|issue| issue.field == "metadata.createdAt"));

    let mut bad_operation = endpoint();
    let ProtocolExtensionV2::Http(http) = &mut bad_operation.operation.extension;
    http.method = "TRACE".into();
    assert!(validate_endpoint_v2(&bad_operation)
        .iter()
        .any(|issue| issue.field == "operation.extension.method"));

    let mut bad_timeout = endpoint();
    bad_timeout.operation.execution.timeout_ms = 0;
    assert!(validate_endpoint_v2(&bad_timeout)
        .iter()
        .any(|issue| issue.field == "operation.execution.timeoutMs"));
}

fn mixed_tree() -> EndpointTreeV2 {
    let mut outer = folder(F1, "Users");
    let mut inner = folder(F2, "Admin");
    inner.children.push(EndpointNodeV2::Endpoint {
        endpoint_id: EP_ID.into(),
    });
    outer.children.push(EndpointNodeV2::Folder(inner));
    EndpointTreeV2 {
        collection_id: COL_ID.into(),
        revision: REV.into(),
        nodes: vec![
            EndpointNodeV2::Folder(outer),
            EndpointNodeV2::Endpoint {
                endpoint_id: EP_B.into(),
            },
        ],
    }
}

#[test]
fn endpoint_tree_validation_and_helpers_cover_mixed_tree() {
    let tree = mixed_tree();
    assert!(validate_endpoint_tree_v2(&tree, COL_ID).is_empty());
    assert_eq!(
        endpoint_tree_endpoint_ids(&tree),
        vec![EP_ID.to_owned(), EP_B.to_owned()]
    );
    assert_eq!(
        endpoint_tree_folder_ids(&tree),
        vec![F1.to_owned(), F2.to_owned()]
    );
    assert!(endpoint_tree_contains_endpoint(&tree, EP_ID));
    assert!(!endpoint_tree_contains_endpoint(
        &tree,
        "ep-cccccccccccccccccccccccccccccccc"
    ));
    assert!(find_endpoint_folder(&tree, F2).is_some());
    assert!(find_endpoint_folder(&tree, "fld-cccccccccccccccccccccccccccccccc").is_none());
    let chain = endpoint_parent_folder_chain(&tree, EP_ID).unwrap();
    assert_eq!(
        chain
            .iter()
            .map(|folder| folder.id.as_str())
            .collect::<Vec<_>>(),
        vec![F2, F1]
    );
    let root_chain = endpoint_parent_folder_chain(&tree, EP_B).unwrap();
    assert!(root_chain.is_empty());

    let mut wrong_collection = tree.clone();
    wrong_collection.collection_id = "col-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into();
    assert!(validate_endpoint_tree_v2(&wrong_collection, COL_ID)
        .iter()
        .any(|issue| issue.field == "collectionId"));

    let mut wrong_revision = tree.clone();
    wrong_revision.revision = "rev-bad".into();
    assert!(validate_endpoint_tree_v2(&wrong_revision, COL_ID)
        .iter()
        .any(|issue| issue.field == "revision"));

    let mut duplicate_folder = tree.clone();
    let duplicate = folder(F1, "Duplicate");
    if let EndpointNodeV2::Folder(outer) = &mut duplicate_folder.nodes[0] {
        outer.children.push(EndpointNodeV2::Folder(duplicate));
    }
    assert!(validate_endpoint_tree_v2(&duplicate_folder, COL_ID)
        .iter()
        .any(|issue| issue.field == "nodes[0].children[1].id"));

    let mut duplicate_endpoint = tree.clone();
    duplicate_endpoint.nodes.push(EndpointNodeV2::Endpoint {
        endpoint_id: EP_ID.into(),
    });
    assert!(validate_endpoint_tree_v2(&duplicate_endpoint, COL_ID)
        .iter()
        .any(|issue| issue.field == "nodes[2].endpointId"));

    let mut bad_folder = tree.clone();
    if let EndpointNodeV2::Folder(outer) = &mut bad_folder.nodes[0] {
        outer.name = " Bad ".into();
        outer.auth_mode = AuthMode::Config;
        outer.auth_ref = None;
        outer.variables = Override::Set(vec![KeyValue::enabled("bad key", "v")]);
        outer.timeout_ms = Override::Set(0);
        outer.network = Override::Set(RequestNetwork {
            retry_max_attempts: Some(99),
            ..RequestNetwork::default()
        });
    }
    let issues = validate_endpoint_tree_v2(&bad_folder, COL_ID);
    for field in [
        "nodes[0].name",
        "nodes[0].authRef",
        "nodes[0].variables[0].key",
        "nodes[0].timeoutMs",
        "nodes[0].network.retryMaxAttempts",
    ] {
        assert!(
            issues.iter().any(|issue| issue.field == field),
            "missing field issue {field}: {issues:?}"
        );
    }

    let mut deep = EndpointFolder::new(F1.into(), "Deep".into());
    for index in 1..=MAX_FOLDER_DEPTH {
        let id = format!("fld-{:032x}", index + 10);
        let mut parent = EndpointFolder::new(id, "Deep".into());
        parent.children.push(EndpointNodeV2::Folder(deep));
        deep = parent;
    }
    let deep_tree = EndpointTreeV2 {
        collection_id: COL_ID.into(),
        revision: REV.into(),
        nodes: vec![EndpointNodeV2::Folder(deep)],
    };
    assert!(validate_endpoint_tree_v2(&deep_tree, COL_ID)
        .iter()
        .any(|issue| issue.message.contains("nesting depth")));

    let mut removable = tree.clone();
    assert!(remove_endpoint_node(&mut removable, EP_B));
    assert!(!remove_endpoint_node(&mut removable, EP_B));
    assert_eq!(
        endpoint_tree_endpoint_ids(&removable),
        vec![EP_ID.to_owned()]
    );

    let mut replace_tree = tree.clone();
    let mut updated = folder(F2, "Admin v2");
    updated.timeout_ms = Override::Set(1234);
    assert!(replace_endpoint_folder(&mut replace_tree, &updated));
    assert_eq!(
        find_endpoint_folder(&replace_tree, F2).unwrap().timeout_ms,
        Override::Set(1234)
    );
    assert!(!replace_endpoint_folder(
        &mut replace_tree,
        &folder("fld-cccccccccccccccccccccccccccccccc", "Missing")
    ));
}

#[test]
fn auth_resolution_walks_endpoint_folders_collection_and_blocks_with_none() {
    let collection_config = AuthSetting {
        mode: AuthMode::Config,
        auth_ref: Some(AUTH_B.into()),
    };
    let collection_none = AuthSetting::none();

    let mut inner = folder(F2, "Inner");
    inner.auth_mode = AuthMode::Inherit;
    let mut outer = folder(F1, "Outer");
    outer.auth_mode = AuthMode::Config;
    outer.auth_ref = Some(AUTH_A.into());
    let folders = vec![&inner, &outer];

    let inherit_endpoint = endpoint();
    let auth = auth_ctx(&inherit_endpoint, &folders, collection_config.clone());
    assert_eq!(auth.auth_id, Some(AuthId(AUTH_A.into())));
    assert_eq!(auth.source, EndpointAuthSource::Folder);

    let mut endpoint_config = endpoint();
    endpoint_config.operation.auth = Some(AuthEnvelopeV2 {
        mode: Some(AuthMode::Config),
        reference: Some(AUTH_B.into()),
    });
    let auth = auth_ctx(&endpoint_config, &folders, collection_config.clone());
    assert_eq!(auth.auth_id, Some(AuthId(AUTH_B.into())));
    assert_eq!(auth.source, EndpointAuthSource::Endpoint);

    let mut endpoint_none = endpoint();
    endpoint_none.operation.auth = Some(AuthEnvelopeV2 {
        mode: Some(AuthMode::None),
        reference: None,
    });
    let auth = auth_ctx(&endpoint_none, &folders, collection_config.clone());
    assert_eq!(auth, EffectiveEndpointAuth::none());

    let mut folder_none = folder(F2, "Inner");
    folder_none.auth_mode = AuthMode::None;
    let auth = auth_ctx(
        &endpoint(),
        &[&folder_none, &outer],
        collection_config.clone(),
    );
    assert_eq!(auth, EffectiveEndpointAuth::none());

    let auth = auth_ctx(&endpoint(), &[], collection_config);
    assert_eq!(auth.auth_id, Some(AuthId(AUTH_B.into())));
    assert_eq!(auth.source, EndpointAuthSource::Collection);

    let auth = auth_ctx(&endpoint(), &[], collection_none);
    assert_eq!(auth, EffectiveEndpointAuth::none());
}

fn variable_pairs(rows: &[KeyValue]) -> Vec<(&str, &str)> {
    rows.iter()
        .map(|row| (row.key.as_str(), row.value.as_str()))
        .collect()
}

fn resolve_with_vars(
    endpoint: &Endpoint,
    folders: &[&EndpointFolder],
    collection: &[KeyValue],
    globals: &[KeyValue],
) -> EffectiveEndpoint {
    let collection_auth = AuthSetting::none();
    let network = NetworkSettings::default();
    let context = EndpointInheritanceContext {
        folder_chain: folders,
        collection_auth: &collection_auth,
        collection_variables: collection,
        global_variables: globals,
        workspace_network: &network,
    };
    resolve_endpoint_effective(endpoint, &context).unwrap()
}

#[test]
fn variables_merge_by_key_nearest_first_and_keep_unshadowed_outer_rows() {
    let mut ep = endpoint();
    ep.operation.variables = vec![
        KeyValue::enabled("a", "endpoint"),
        KeyValue::enabled("b", "endpoint"),
    ];
    let mut inner = folder(F2, "Inner");
    inner.variables = Override::Set(vec![
        KeyValue::enabled("b", "f2"),
        KeyValue::enabled("c", "f2"),
        KeyValue::enabled("c", "f2-duplicate"),
    ]);
    let mut outer = folder(F1, "Outer");
    outer.variables = Override::Set(vec![
        KeyValue::enabled("c", "f1"),
        KeyValue::enabled("d", "f1"),
    ]);
    let collection = vec![
        KeyValue::enabled("d", "collection"),
        KeyValue::enabled("e", "collection"),
        KeyValue {
            key: "g".into(),
            value: "collection-disabled".into(),
            enabled: false,
        },
    ];
    let globals = vec![
        KeyValue::enabled("e", "global"),
        KeyValue::enabled("f", "global"),
        KeyValue::enabled("g", "global"),
    ];
    let effective = resolve_with_vars(&ep, &[&inner, &outer], &collection, &globals);
    assert_eq!(
        variable_pairs(&effective.variables),
        vec![
            ("a", "endpoint"),
            ("b", "endpoint"),
            ("c", "f2"),
            ("c", "f2-duplicate"),
            ("d", "f1"),
            ("e", "collection"),
            ("g", "collection-disabled"),
            ("f", "global"),
        ]
    );
}

#[test]
fn variables_clear_blocks_ancestors_collection_and_globals() {
    let mut ep = endpoint();
    ep.operation.variables = vec![KeyValue::enabled("a", "endpoint")];
    let mut inner = folder(F2, "Inner");
    inner.variables = Override::Clear;
    let mut outer = folder(F1, "Outer");
    outer.variables = Override::Set(vec![KeyValue::enabled("x", "f1")]);
    let collection = vec![KeyValue::enabled("c", "collection")];
    let globals = vec![KeyValue::enabled("g", "global")];

    let effective = resolve_with_vars(&ep, &[&inner, &outer], &collection, &globals);
    assert_eq!(
        variable_pairs(&effective.variables),
        vec![("a", "endpoint")]
    );

    // Clear on the nearest folder blocks every outer layer, including ancestor folders.
    inner.variables = Override::Set(vec![KeyValue::enabled("own", "f2")]);
    let effective = resolve_with_vars(&ep, &[&inner, &outer], &collection, &globals);
    assert_eq!(
        variable_pairs(&effective.variables),
        vec![
            ("a", "endpoint"),
            ("own", "f2"),
            ("x", "f1"),
            ("c", "collection"),
            ("g", "global")
        ]
    );
    inner.variables = Override::Clear;
    let effective = resolve_with_vars(&ep, &[&inner, &outer], &collection, &globals);
    assert_eq!(
        variable_pairs(&effective.variables),
        vec![("a", "endpoint")]
    );
}

#[test]
fn scripts_resolve_per_slot_with_clear_blocking() {
    let mut ep = endpoint();
    ep.operation.scripts = ScriptsV2 {
        pre_request: Some("ep-pre".into()),
        post_response: None,
    };
    let inner_slots = ScriptSlots {
        pre_request: Override::Set("f2-pre".into()),
        post_response: Override::Clear,
    };
    let mut inner = folder(F2, "Inner");
    inner.scripts = Override::Set(inner_slots);
    let outer_slots = ScriptSlots {
        pre_request: Override::Set("f1-pre".into()),
        post_response: Override::Set("f1-post".into()),
    };
    let mut outer = folder(F1, "Outer");
    outer.scripts = Override::Set(outer_slots.clone());

    let effective = resolve_with_vars(&ep, &[&inner, &outer], &[], &[]);
    assert_eq!(effective.scripts.pre_request.as_deref(), Some("ep-pre"));
    assert_eq!(effective.scripts.post_response, None);

    ep.operation.scripts = ScriptsV2::default();
    let effective = resolve_with_vars(&ep, &[&inner, &outer], &[], &[]);
    assert_eq!(effective.scripts.pre_request.as_deref(), Some("f2-pre"));
    assert_eq!(effective.scripts.post_response, None);

    inner.scripts = Override::Set(ScriptSlots {
        pre_request: Override::Inherit,
        post_response: Override::Set("f2-post".into()),
    });
    let effective = resolve_with_vars(&ep, &[&inner, &outer], &[], &[]);
    assert_eq!(effective.scripts.pre_request.as_deref(), Some("f1-pre"));
    assert_eq!(effective.scripts.post_response.as_deref(), Some("f2-post"));

    inner.scripts = Override::Clear;
    let effective = resolve_with_vars(&ep, &[&inner, &outer], &[], &[]);
    assert_eq!(effective.scripts, ScriptsV2::default());

    let effective = resolve_with_vars(&ep, &[&folder(F2, "Bare"), &folder(F1, "Bare")], &[], &[]);
    assert_eq!(effective.scripts, ScriptsV2::default());
}

#[test]
fn timeout_endpoint_default_inherits_and_explicit_value_wins_or_clears() {
    let mut inner = folder(F2, "Inner");
    inner.timeout_ms = Override::Set(6000);
    let mut outer = folder(F1, "Outer");
    outer.timeout_ms = Override::Set(5000);

    let effective = resolve_with_vars(&endpoint(), &[&inner, &outer], &[], &[]);
    assert_eq!(effective.execution.timeout_ms, 6000);

    let mut explicit = endpoint();
    explicit.operation.execution.timeout_ms = 8000;
    let effective = resolve_with_vars(&explicit, &[&inner, &outer], &[], &[]);
    assert_eq!(effective.execution.timeout_ms, 8000);

    inner.timeout_ms = Override::Clear;
    let effective = resolve_with_vars(&endpoint(), &[&inner, &outer], &[], &[]);
    assert_eq!(effective.execution.timeout_ms, 30_000);

    let effective = resolve_with_vars(&endpoint(), &[&folder(F2, "Bare")], &[], &[]);
    assert_eq!(effective.execution.timeout_ms, 30_000);
}

#[test]
fn network_merges_per_field_and_clear_blocks_outer_layers() {
    let mut ep = endpoint();
    ep.operation.execution.network = Some(RequestNetwork {
        follow_redirects: Some(false),
        retry_max_attempts: Some(2),
        ..RequestNetwork::default()
    });
    let mut inner = folder(F2, "Inner");
    inner.network = Override::Set(RequestNetwork {
        retry_max_attempts: Some(4),
        max_redirects: Some(1),
        ..RequestNetwork::default()
    });
    let mut outer = folder(F1, "Outer");
    outer.network = Override::Set(RequestNetwork {
        retry_max_attempts: Some(6),
        max_redirects: Some(2),
        tls_insecure_skip_verify: Some(true),
        ..RequestNetwork::default()
    });

    let effective = resolve_with_vars(&ep, &[&inner, &outer], &[], &[]);
    let merged = effective.execution.network.as_ref().unwrap();
    assert_eq!(merged.follow_redirects, Some(false));
    assert_eq!(merged.retry_max_attempts, Some(2));
    assert_eq!(merged.max_redirects, Some(1));
    assert_eq!(merged.tls_insecure_skip_verify, Some(true));
    assert!(!effective.network_settings.follow_redirects);
    assert_eq!(effective.network_settings.retry.max_attempts, 2);
    assert_eq!(effective.network_settings.max_redirects, 1);
    assert!(effective.network_settings.tls.insecure_skip_verify);

    inner.network = Override::Clear;
    let effective = resolve_with_vars(&endpoint(), &[&inner, &outer], &[], &[]);
    assert_eq!(effective.execution.network, None);
    assert_eq!(effective.network_settings, NetworkSettings::default());

    inner.network = Override::Inherit;
    let effective = resolve_with_vars(&endpoint(), &[&inner, &outer], &[], &[]);
    let merged = effective.execution.network.as_ref().unwrap();
    assert_eq!(merged.retry_max_attempts, Some(6));
    assert_eq!(merged.max_redirects, Some(2));
    assert_eq!(merged.tls_insecure_skip_verify, Some(true));
}

#[test]
fn resolve_endpoint_in_tree_uses_parent_chain_and_returns_none_outside_tree() {
    let tree = mixed_tree();
    let mut ep = endpoint();
    ep.operation.variables = vec![KeyValue::enabled("a", "endpoint")];
    let collection_auth = AuthSetting::none();
    let collection_vars = vec![KeyValue::enabled("c", "collection")];
    let globals = vec![KeyValue::enabled("g", "global")];
    let network = NetworkSettings::default();
    let resolved = resolve_endpoint_in_tree(
        &tree,
        &ep,
        &collection_auth,
        &collection_vars,
        &globals,
        &network,
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        variable_pairs(&resolved.variables),
        vec![("a", "endpoint"), ("c", "collection"), ("g", "global")]
    );

    let mut missing = ep.clone();
    missing.id = EndpointId("ep-cccccccccccccccccccccccccccccccc".into());
    assert!(resolve_endpoint_in_tree(
        &tree,
        &missing,
        &collection_auth,
        &collection_vars,
        &globals,
        &network
    )
    .is_none());
}
