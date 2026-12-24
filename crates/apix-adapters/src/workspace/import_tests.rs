//! Batch import persistence, failure injection and recovery tests.

use std::fs;
use std::time::Duration;

use crate::ids::UuidGenerator;
use crate::workspace::*;
use apix_core::domain::{
    error_codes, BodyKind, ImportApplyWrite, ImportConflictPolicy, ImportFormat, ImportSource,
    ImportWriteItem, KeyValue, RequestDraft, RequestHooks, RequestId,
};
use apix_core::ports::WorkspaceRepository;
use tempfile::TempDir;

fn repository(root: &Path) -> FileWorkspaceRepository {
    FileWorkspaceRepository::new(root.to_path_buf(), Arc::new(UuidGenerator))
}

fn draft(name: &str, url: &str, method: &str) -> RequestDraft {
    RequestDraft {
        id: None,
        name: Some(name.to_owned()),
        method: method.to_owned(),
        url: url.to_owned(),
        query: vec![KeyValue::enabled("page", "1")],
        headers: vec![KeyValue::enabled("Accept", "application/json")],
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

fn write(
    collection_name: &str,
    variables: Vec<KeyValue>,
    items: Vec<(&str, Vec<&str>, &str, &str)>, // item_id, folder_path, name, url
) -> ImportApplyWrite {
    ImportApplyWrite {
        collection_name: collection_name.to_owned(),
        collection_variables: variables,
        items: items
            .into_iter()
            .map(|(item_id, folder, name, url)| ImportWriteItem {
                item_id: item_id.to_owned(),
                source_path: format!("fixture.{item_id}"),
                folder_path: folder.into_iter().map(str::to_owned).collect(),
                draft: draft(name, url, "GET"),
                source: Some(ImportSource::new(
                    ImportFormat::Openapi,
                    format!("openapi:GET {url}"),
                )),
            })
            .collect(),
        conflict_policy: ImportConflictPolicy::Skip,
    }
}

fn file_bytes(path: &Path) -> Vec<u8> {
    fs::read(path).unwrap_or_default()
}

fn pending_tx_path(root: &Path) -> PathBuf {
    root.join(".apix").join("pending-tx.json")
}

fn collection_dirs(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(root.join("collections"))
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.path().is_dir())
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

fn crash_journal(collection_id: &str, request_ids: &[String]) -> String {
    serde_json::json!({
        "version": 1,
        "kind": "applyImport",
        "collectionId": collection_id,
        "requestIds": request_ids,
    })
    .to_string()
}

#[tokio::test]
async fn apply_import_creates_new_collection_tree_and_preserves_existing_bytes() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let repo = repository(&root);
    repo.open().await.unwrap();
    let old_apix = file_bytes(&root.join("apix.yaml"));
    let old_collection = file_bytes(&root.join("collections/col-default/collection.yaml"));
    let default_request = fs::read_dir(root.join("collections/col-default/requests"))
        .unwrap()
        .flatten()
        .find(|entry| entry.path().extension().is_some_and(|ext| ext == "yaml"))
        .unwrap()
        .path();
    let old_request = file_bytes(&default_request);
    let old_env = file_bytes(&root.join("environments/env-default.yaml"));

    let result = repo
        .apply_import_impl(write(
            "Imported",
            vec![KeyValue::enabled("baseUrl", "https://example.test")],
            vec![
                (
                    "item-1",
                    vec!["Users"],
                    "List users",
                    "https://example.test/users",
                ),
                (
                    "item-2",
                    vec!["Users", "Admin"],
                    "List admins",
                    "https://example.test/admins",
                ),
            ],
        ))
        .unwrap();
    assert!(result.collection_id.starts_with("col-"));
    assert_eq!(result.collection_name, "Imported");
    assert_eq!(result.created.len(), 2);
    assert!(result.skipped.is_empty());
    assert!(result.conflicts.is_empty());
    assert_ne!(file_bytes(&root.join("apix.yaml")), old_apix);
    assert_eq!(
        file_bytes(&root.join("collections/col-default/collection.yaml")),
        old_collection
    );
    assert_eq!(file_bytes(&default_request), old_request);
    assert_eq!(
        file_bytes(&root.join("environments/env-default.yaml")),
        old_env
    );
    assert!(!pending_tx_path(&root).exists());
    assert!(root
        .join("collections")
        .join(&result.collection_id)
        .join("variables.yaml")
        .is_file());

    let view = repo.open().await.unwrap();
    assert_eq!(view.collections.len(), 2);
    let imported = view
        .collections
        .iter()
        .find(|collection| collection.id == result.collection_id)
        .unwrap();
    assert_eq!(imported.name, "Imported");
    assert_eq!(imported.nodes.len(), 1);
    let CollectionNode::Folder { name, children, .. } = &imported.nodes[0] else {
        panic!("expected folder")
    };
    assert_eq!(name, "Users");
    assert_eq!(children.len(), 2);
    let CollectionNode::Folder { name, children, .. } = &children[1] else {
        panic!("expected nested folder")
    };
    assert_eq!(name, "Admin");
    assert_eq!(children.len(), 1);

    let loaded = repo
        .load_request(&result.created[0].request_id)
        .await
        .unwrap();
    let source = loaded.import_source.as_ref().unwrap();
    assert_eq!(source.kind, ImportFormat::Openapi);
    assert_eq!(source.key, "openapi:GET https://example.test/users");
    assert_eq!(loaded.query, vec![KeyValue::enabled("page", "1")]);
    let variables = repo
        .load_collection_variables(&result.collection_id)
        .await
        .unwrap();
    assert_eq!(
        variables.variables,
        vec![KeyValue::enabled("baseUrl", "https://example.test")]
    );

    // Saving an existing imported request without a new source keeps its importSource.
    let mut updated = draft("Renamed", "https://example.test/users", "POST");
    updated.id = Some(loaded.id.clone());
    updated.base_revision = Some(loaded.revision.clone());
    let saved = repo.save_request(updated).await.unwrap();
    assert_eq!(
        saved.import_source.as_ref().unwrap().key,
        "openapi:GET https://example.test/users"
    );
}

#[tokio::test]
async fn apply_import_without_variables_does_not_create_variables_file() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let repo = repository(&root);
    repo.open().await.unwrap();
    let result = repo
        .apply_import_impl(write(
            "No Vars",
            vec![],
            vec![("item-1", vec![], "Ping", "https://example.test/ping")],
        ))
        .unwrap();
    assert!(!root
        .join("collections")
        .join(&result.collection_id)
        .join("variables.yaml")
        .exists());
}

#[tokio::test]
async fn apply_import_failure_at_every_yaml_write_rolls_back_and_retry_succeeds() {
    let expected_writes = 5usize; // variables, request 1, request 2, collection.yaml, apix.yaml
    for allowed in 0..expected_writes {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join("workspace");
        let repo = repository(&root);
        repo.open().await.unwrap();
        let apix_before = file_bytes(&root.join("apix.yaml"));
        let request = write(
            "Failing Import",
            vec![KeyValue::enabled("baseUrl", "https://example.test")],
            vec![
                ("item-1", vec!["A"], "One", "https://example.test/one"),
                ("item-2", vec!["B"], "Two", "https://example.test/two"),
            ],
        );
        repo.fail_yaml_writes_after(allowed);
        let error = repo.apply_import_impl(request.clone()).unwrap_err();
        assert_eq!(error.code, error_codes::STORAGE_ERROR, "allowed={allowed}");
        assert_eq!(file_bytes(&root.join("apix.yaml")), apix_before);
        assert!(!pending_tx_path(&root).exists());
        assert_eq!(collection_dirs(&root), vec!["col-default".to_owned()]);
        assert!(repo.open().await.is_ok());

        let retried = repo.apply_import_impl(request).unwrap();
        assert_eq!(retried.created.len(), 2);
        assert_eq!(collection_dirs(&root).len(), 2);
    }
}

#[tokio::test]
async fn apply_import_lock_contention_writes_nothing() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let repo = repository(&root);
    repo.open().await.unwrap();
    let apix_before = file_bytes(&root.join("apix.yaml"));
    let collection_before = file_bytes(&root.join("collections/col-default/collection.yaml"));
    let guard = repo.lock().unwrap();
    let contender = FileWorkspaceRepository::new(root.clone(), Arc::new(UuidGenerator))
        .with_lock_timeout(Duration::from_millis(50));
    let error = contender
        .apply_import_impl(write(
            "Locked",
            vec![],
            vec![("item-1", vec![], "Ping", "https://example.test/ping")],
        ))
        .unwrap_err();
    assert_eq!(error.code, error_codes::WORKSPACE_LOCKED);
    drop(guard);
    assert_eq!(file_bytes(&root.join("apix.yaml")), apix_before);
    assert_eq!(
        file_bytes(&root.join("collections/col-default/collection.yaml")),
        collection_before
    );
    assert_eq!(collection_dirs(&root), vec!["col-default".to_owned()]);
    assert!(!pending_tx_path(&root).exists());
}

#[tokio::test]
async fn source_conflict_policy_skip_and_keep_both_and_collection_name_conflicts() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let repo = repository(&root);
    repo.open().await.unwrap();
    let first = repo
        .apply_import_impl(write(
            "First",
            vec![],
            vec![("item-1", vec![], "Ping", "https://example.test/ping")],
        ))
        .unwrap();
    assert_eq!(first.created.len(), 1);

    let mut skip = write(
        "Second",
        vec![],
        vec![("item-1", vec![], "Ping again", "https://example.test/ping")],
    );
    skip.conflict_policy = ImportConflictPolicy::Skip;
    let skipped = repo.apply_import_impl(skip).unwrap();
    assert!(skipped.created.is_empty());
    assert_eq!(skipped.skipped.len(), 1);
    assert_eq!(
        skipped.skipped[0].existing_request_id.as_ref(),
        Some(&first.created[0].request_id)
    );
    assert_eq!(skipped.conflicts.len(), 1);
    assert_eq!(skipped.conflicts[0].action, "skip");

    let mut keep_both = write(
        "Third",
        vec![],
        vec![(
            "item-1",
            vec![],
            "Ping duplicate",
            "https://example.test/ping",
        )],
    );
    keep_both.conflict_policy = ImportConflictPolicy::KeepBoth;
    let kept = repo.apply_import_impl(keep_both).unwrap();
    assert_eq!(kept.created.len(), 1);
    assert!(kept.skipped.is_empty());
    assert_eq!(kept.conflicts[0].action, "keepBoth");
    let kept_request = repo
        .load_request(&kept.created[0].request_id)
        .await
        .unwrap();
    assert_eq!(
        kept_request.import_source.as_ref().unwrap().key,
        "openapi:GET https://example.test/ping"
    );

    let mut name_skip = write(
        "Default",
        vec![],
        vec![("item-1", vec![], "Other", "https://example.test/other")],
    );
    name_skip.conflict_policy = ImportConflictPolicy::Skip;
    let conflict = repo.apply_import_impl(name_skip).unwrap_err();
    assert_eq!(conflict.code, error_codes::IMPORT_CONFLICT);
    assert_eq!(
        conflict.details.get("collectionName").map(String::as_str),
        Some("Default")
    );
    let mut name_keep = write(
        "Default",
        vec![],
        vec![("item-1", vec![], "Other", "https://example.test/other")],
    );
    name_keep.conflict_policy = ImportConflictPolicy::KeepBoth;
    let renamed = repo.apply_import_impl(name_keep).unwrap();
    assert_eq!(renamed.collection_name, "Default (2)");
}

#[tokio::test]
async fn crash_recovery_removes_uncommitted_import_and_rolls_forward_committed_collection() {
    // Case A: journal + request file but no collection.yaml -> rollback cleanup.
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let repo = repository(&root);
    repo.open().await.unwrap();
    let collection_id = format!("col-{}", "a".repeat(32));
    let request_id = format!("req-{}", "b".repeat(32));
    fs::create_dir_all(
        root.join("collections")
            .join(&collection_id)
            .join("requests"),
    )
    .unwrap();
    fs::write(
        root.join("collections")
            .join(&collection_id)
            .join("requests")
            .join(format!("{request_id}.yaml")),
        "partial: true\n",
    )
    .unwrap();
    fs::write(
        pending_tx_path(&root),
        crash_journal(&collection_id, std::slice::from_ref(&request_id)),
    )
    .unwrap();
    let view = repo.open().await.unwrap();
    assert_eq!(view.collections.len(), 1);
    assert!(!root.join("collections").join(&collection_id).exists());
    assert!(!pending_tx_path(&root).exists());

    // Case B: full collection.yaml/request written, journal present, not yet linked in apix.yaml.
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let repo = repository(&root);
    repo.open().await.unwrap();
    let collection_id = format!("col-{}", "c".repeat(32));
    let request_id = format!("req-{}", "d".repeat(32));
    fs::create_dir_all(
        root.join("collections")
            .join(&collection_id)
            .join("requests"),
    )
    .unwrap();
    let file = RequestFile::from_draft(
        request_id.clone(),
        "rev-00000000000000000000000000000001".into(),
        &draft("Recovered", "https://example.test/recovered", "GET"),
    );
    repo.write_yaml_checked(
        &root
            .join("collections")
            .join(&collection_id)
            .join("requests")
            .join(format!("{request_id}.yaml")),
        &file,
    )
    .unwrap();
    let nodes = vec![CollectionNode::Request {
        request_id: request_id.clone(),
    }];
    repo.write_collection_nodes(
        &collection_id,
        "Recovered Collection",
        &nodes,
        AuthMode::None,
        None,
    )
    .unwrap();
    fs::write(
        pending_tx_path(&root),
        crash_journal(&collection_id, std::slice::from_ref(&request_id)),
    )
    .unwrap();
    let view = repo.open().await.unwrap();
    assert_eq!(view.collections.len(), 2);
    assert!(view
        .collections
        .iter()
        .any(|collection| collection.id == collection_id
            && collection.name == "Recovered Collection"));
    assert!(!pending_tx_path(&root).exists());
    let loaded = repo.load_request(&RequestId(request_id)).await.unwrap();
    assert_eq!(loaded.url, "https://example.test/recovered");

    // Case C: linked valid collection with a stale journal -> clear journal, keep collection.
    fs::write(
        pending_tx_path(&root),
        crash_journal(&collection_id, &[format!("req-{}", "d".repeat(32))]),
    )
    .unwrap();
    let view = repo.open().await.unwrap();
    assert_eq!(view.collections.len(), 2);
    assert!(!pending_tx_path(&root).exists());
}
