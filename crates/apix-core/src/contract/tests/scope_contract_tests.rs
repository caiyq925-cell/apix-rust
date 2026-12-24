//! V0.1-008 variable-scope contract regression tests.

use super::*;

#[test]
fn variable_scope_contracts_defaults_commands_and_typescript_bindings() {
    let scope = PlainVariableScope::from(domain::PlainVariableScope {
        variables: vec![domain::KeyValue {
            key: "base".into(),
            value: "http://example.test".into(),
            enabled: true,
        }],
        revision: Some("rev-0123456789abcdef0123456789abcdef".into()),
    });
    let wire = to_value(&scope).unwrap();
    assert_eq!(
        wire,
        json!({
            "variables": [{"key": "base", "value": "http://example.test", "enabled": true}],
            "revision": "rev-0123456789abcdef0123456789abcdef"
        })
    );
    let empty: PlainVariableScope = from_value(json!({"variables": [], "revision": null})).unwrap();
    assert_eq!(empty.revision, None);

    let globals: GlobalsUpdateParams = from_value(json!({
        "variables": [{"key": "a", "value": "1", "enabled": true}],
        "baseRevision": null
    }))
    .unwrap();
    assert_eq!(globals.variables[0].key, "a");
    assert_eq!(globals.base_revision, None);

    let collection_load: CollectionVariablesLoadParams =
        from_value(json!({"collectionId": "col-default"})).unwrap();
    assert_eq!(collection_load.collection_id, "col-default");
    let collection_update: CollectionVariablesUpdateParams = from_value(json!({
        "collectionId": "col-default",
        "variables": [],
        "baseRevision": "rev-0123456789abcdef0123456789abcdef"
    }))
    .unwrap();
    assert_eq!(
        collection_update.base_revision.as_deref(),
        Some("rev-0123456789abcdef0123456789abcdef")
    );

    // Legacy callers may omit the new optional fields; serde defaults keep them compatible.
    let legacy_draft: RequestDraft = from_value(legacy_draft_or_default()).unwrap();
    assert!(legacy_draft.variables.is_empty());
    let save: RequestSaveParams = from_value(json!({"draft": legacy_draft_or_default()})).unwrap();
    assert!(save.temporary_variables.is_empty());
    assert_eq!(save.placement, None);
    let execute: RequestExecuteParams =
        from_value(json!({"draft": legacy_draft_or_default()})).unwrap();
    assert_eq!(execute.collection_id, None);
    assert_eq!(execute.parent_folder_id, None);
    assert!(execute.temporary_variables.is_empty());
    let example_save: ExampleSaveParams = from_value(json!({
        "draft": {
            "id": null,
            "requestId": "req-1",
            "name": "Example",
            "request": {
                "method": "GET",
                "url": "http://example.test/",
                "query": [],
                "headers": [],
                "bodyKind": "none",
                "body": "",
                "formFields": [],
                "preRequestScript": null,
                "postResponseScript": null,
                "timeoutMs": "30000",
                "authRef": null
            },
            "response": null,
            "baseRevision": null
        }
    }))
    .unwrap();
    assert!(example_save.temporary_variables.is_empty());
    let request_wire = to_value(&legacy_draft).unwrap();
    assert_eq!(request_wire["variables"], json!([]));

    let generated = typescript_bindings();
    for needle in [
            "export type PlainVariableScope = { variables: Array<KeyValue>, revision: string | null, };",
            "export type GlobalsUpdateParams = { variables: Array<KeyValue>, baseRevision: string | null, };",
            "export type CollectionVariablesLoadParams = { collectionId: string, };",
            "export type CollectionVariablesUpdateParams = { collectionId: string, variables: Array<KeyValue>, baseRevision: string | null, };",
            "variables: Array<KeyValue>",
            "temporaryVariables?: Array<KeyValue>",
            "collectionId?: string | null",
            "parentFolderId?: string | null",
            "export const GLOBALS_LOAD_COMMAND = 'globals_load' as const;",
            "export const GLOBALS_UPDATE_COMMAND = 'globals_update' as const;",
            "export const COLLECTION_VARIABLES_LOAD_COMMAND = 'collection_variables_load' as const;",
            "export const COLLECTION_VARIABLES_UPDATE_COMMAND = 'collection_variables_update' as const;",
        ] {
            assert!(generated.contains(needle), "missing generated text: {needle}");
        }
    assert_eq!(IPC_CONTRACT_VERSION, "2");
    assert_eq!(WORKSPACE_FORMAT_VERSION, 1);
}

#[test]
fn request_execute_parent_folder_wire_shape_is_backward_compatible() {
    let folder_id = "fld-0123456789abcdef0123456789abcdef";
    // Omitted field (legacy callers): absent on the wire and defaults to None.
    let omitted: RequestExecuteParams =
        from_value(json!({"draft": legacy_draft_or_default()})).unwrap();
    assert_eq!(omitted.parent_folder_id, None);
    let wire = to_value(&omitted).unwrap();
    assert!(wire.get("parentFolderId").is_none());
    assert!(wire.get("collectionId").is_none());

    // Explicit null: parses as None and is omitted when serialized back.
    let explicit_null: RequestExecuteParams = from_value(json!({
        "draft": legacy_draft_or_default(),
        "collectionId": "col-default",
        "parentFolderId": null
    }))
    .unwrap();
    assert_eq!(explicit_null.parent_folder_id, None);
    assert_eq!(explicit_null.collection_id.as_deref(), Some("col-default"));
    let wire = to_value(&explicit_null).unwrap();
    assert!(wire.get("parentFolderId").is_none());

    // Explicit folder id: preserved on the wire as camelCase parentFolderId.
    let explicit_value: RequestExecuteParams = from_value(json!({
        "draft": legacy_draft_or_default(),
        "collectionId": "col-default",
        "parentFolderId": folder_id
    }))
    .unwrap();
    assert_eq!(explicit_value.parent_folder_id.as_deref(), Some(folder_id));
    let wire = to_value(&explicit_value).unwrap();
    assert_eq!(wire["parentFolderId"], folder_id);
    assert_eq!(wire["collectionId"], "col-default");

    let generated = typescript_bindings();
    assert!(generated.contains(
        "export type RequestExecuteParams = { draft: RequestDraft, collectionId?: string | null, parentFolderId?: string | null, temporaryVariables?: Array<KeyValue>, };"
    ));
    assert_eq!(IPC_CONTRACT_VERSION, "2");
}
