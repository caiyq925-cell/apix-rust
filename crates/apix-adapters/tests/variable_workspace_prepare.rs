//! V0.1-008-R1 C2 regressions: variable writes must run the full workspace preparation
//! pipeline (temp cleanup, pending transaction recovery, initialization, legacy env migration).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use apix_adapters::compose_with_keychain;
use apix_adapters::keychain::MemoryKeychain;
use apix_core::application::Application;
use apix_core::domain::KeyValue;
use tempfile::TempDir;

fn app_at(root: PathBuf) -> Application {
    compose_with_keychain(root, Arc::new(MemoryKeychain::new())).unwrap()
}

fn row(key: &str, value: &str) -> Vec<KeyValue> {
    vec![KeyValue::enabled(key, value)]
}

fn safe_request_id() -> &'static str {
    "req-0123456789abcdef0123456789abcdef"
}

fn write_orphan_transaction(root: &Path, request_id: &str) -> PathBuf {
    let request_path = root
        .join("collections")
        .join("col-default")
        .join("requests")
        .join(format!("{request_id}.yaml"));
    fs::create_dir_all(request_path.parent().unwrap()).unwrap();
    fs::write(&request_path, "orphan: true\n").unwrap();
    let request_dir = request_path.with_extension("");
    fs::create_dir_all(&request_dir).unwrap();
    fs::write(request_dir.join("leftover.txt"), b"orphan").unwrap();
    let journal = root.join(".apix").join("pending-tx.json");
    fs::create_dir_all(journal.parent().unwrap()).unwrap();
    fs::write(
        &journal,
        format!(
            r#"{{"version":1,"kind":"createRequest","requestId":"{request_id}","collectionId":"col-default"}}"#
        ),
    )
    .unwrap();
    journal
}

fn write_legacy_workspace(root: &Path) {
    fs::create_dir_all(root.join("collections").join("col-default")).unwrap();
    fs::write(
        root.join("apix.yaml"),
        "formatVersion: 1\nid: ws-legacy\nname: Legacy Workspace\ncollections:\n  - col-default\n",
    )
    .unwrap();
    fs::write(
        root.join("collections")
            .join("col-default")
            .join("collection.yaml"),
        "formatVersion: 1\nid: col-default\nname: Default\nrequestIds: []\n",
    )
    .unwrap();
}

#[tokio::test]
async fn globals_update_prepares_an_uninitialized_root_before_saving() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(root.clone());

    let saved = app
        .globals_update(row("base", "https://api.example.test"), None)
        .await
        .unwrap();
    assert!(saved.revision.as_deref().unwrap().starts_with("rev-"));
    assert!(root.join("apix.yaml").exists());
    assert!(root
        .join("collections")
        .join("col-default")
        .join("collection.yaml")
        .exists());
    assert!(
        root.join("collections")
            .join("col-default")
            .join("requests")
            .join(format!("{}.yaml", safe_request_id()))
            .exists()
            || fs::read_dir(
                root.join("collections")
                    .join("col-default")
                    .join("requests")
            )
            .unwrap()
            .count()
                == 1
    );
    assert!(root.join("environments").join("env-default.yaml").exists());
    assert!(root.join("globals.yaml").exists());
    assert!(!root.join(".apix").join("pending-tx.json").exists());
    let opened = app.workspace_open().await.unwrap();
    assert_eq!(opened.requests.len(), 1);
    let loaded = app.globals_load().await.unwrap();
    assert_eq!(loaded.variables, row("base", "https://api.example.test"));
    assert_eq!(loaded.revision, saved.revision);
}

#[tokio::test]
async fn collection_variables_update_prepares_an_uninitialized_root_before_saving() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(root.clone());

    let saved = app
        .collection_variables_update("col-default", row("col_key", "value"), None)
        .await
        .unwrap();
    assert!(saved.revision.is_some());
    assert!(root.join("apix.yaml").exists());
    assert!(root
        .join("collections")
        .join("col-default")
        .join("variables.yaml")
        .exists());
    assert!(root.join("environments").join("env-default.yaml").exists());
    let opened = app.workspace_open().await.unwrap();
    assert_eq!(opened.collections[0].id, "col-default");
    let loaded = app.collection_variables_load("col-default").await.unwrap();
    assert_eq!(loaded.variables, row("col_key", "value"));
    assert_eq!(loaded.revision, saved.revision);
}

#[tokio::test]
async fn globals_update_recovers_pending_transaction_and_cleans_temp_files() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(root.clone());
    app.workspace_open().await.unwrap();

    let journal = write_orphan_transaction(&root, safe_request_id());
    let stale_temp = root.join(".apix.yaml.00000000000000000000000000000000.tmp");
    fs::write(&stale_temp, b"stale").unwrap();
    let orphan = root
        .join("collections")
        .join("col-default")
        .join("requests")
        .join(format!("{}.yaml", safe_request_id()));
    let orphan_dir = orphan.with_extension("");

    let saved = app
        .globals_update(row("prepared", "yes"), None)
        .await
        .unwrap();
    assert!(saved.revision.is_some());
    assert!(
        !journal.exists(),
        "pending transaction journal must be cleared"
    );
    assert!(
        !orphan.exists(),
        "uncommitted orphan request must be rolled back"
    );
    assert!(
        !orphan_dir.exists(),
        "uncommitted request dir must be removed"
    );
    assert!(
        !stale_temp.exists(),
        "stale atomic temp file must be removed"
    );
    let opened = app.workspace_open().await.unwrap();
    assert_eq!(opened.requests.len(), 1);
    assert_eq!(
        app.globals_load().await.unwrap().variables,
        row("prepared", "yes")
    );
}

#[tokio::test]
async fn collection_variables_update_recovers_pending_transaction() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(root.clone());
    app.workspace_open().await.unwrap();

    let journal = write_orphan_transaction(&root, safe_request_id());
    let orphan = root
        .join("collections")
        .join("col-default")
        .join("requests")
        .join(format!("{}.yaml", safe_request_id()));
    let orphan_dir = orphan.with_extension("");

    let saved = app
        .collection_variables_update("col-default", row("prepared", "yes"), None)
        .await
        .unwrap();
    assert!(saved.revision.is_some());
    assert!(!journal.exists());
    assert!(!orphan.exists());
    assert!(!orphan_dir.exists());
    assert_eq!(
        app.collection_variables_load("col-default")
            .await
            .unwrap()
            .variables,
        row("prepared", "yes")
    );
}

#[tokio::test]
async fn variable_updates_migrate_legacy_environment_before_writing_scope_files() {
    let temp_globals = TempDir::new().unwrap();
    let globals_root = temp_globals.path().join("workspace");
    write_legacy_workspace(&globals_root);
    let globals_app = app_at(globals_root.clone());
    globals_app
        .globals_update(row("legacy", "globals"), None)
        .await
        .unwrap();
    assert!(globals_root
        .join("environments")
        .join("env-default.yaml")
        .exists());
    let globals_workspace = fs::read_to_string(globals_root.join("apix.yaml")).unwrap();
    assert!(globals_workspace.contains("environments:"));
    assert!(globals_workspace.contains("activeEnvironment:"));
    assert!(globals_root.join("globals.yaml").exists());

    let temp_collection = TempDir::new().unwrap();
    let collection_root = temp_collection.path().join("workspace");
    write_legacy_workspace(&collection_root);
    let collection_app = app_at(collection_root.clone());
    collection_app
        .collection_variables_update("col-default", row("legacy", "collection"), None)
        .await
        .unwrap();
    assert!(collection_root
        .join("environments")
        .join("env-default.yaml")
        .exists());
    let collection_workspace = fs::read_to_string(collection_root.join("apix.yaml")).unwrap();
    assert!(collection_workspace.contains("environments:"));
    assert!(collection_workspace.contains("activeEnvironment:"));
    assert!(collection_root
        .join("collections")
        .join("col-default")
        .join("variables.yaml")
        .exists());
}
