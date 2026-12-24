//! B2: startup cleanup, instance lock and orphan-blob reclamation tests.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use apix_adapters::cleanup::{
    run_startup_cleanup, BlobReferenceIndex, InstanceLock, InstanceLockState,
};
use apix_adapters::compose_with_report;
use apix_adapters::sqlite::SqliteHistoryRepository;
use apix_core::application::Application;
use apix_core::domain::{
    AppError, BodyKind, ExecutionEvent, ExecutionEventKind, ExecutionId, RequestDraft, RequestHooks,
};
use apix_core::ports::EventSink;
use tempfile::TempDir;
use tokio::sync::mpsc;

const HEX: &str = "0123456789abcdef0123456789abcdef";

struct ChannelSink {
    sender: mpsc::UnboundedSender<ExecutionEvent>,
}

impl EventSink for ChannelSink {
    fn emit(&self, event: ExecutionEvent) {
        let _ = self.sender.send(event);
    }
}

fn draft(method: &str, url: &str) -> RequestDraft {
    RequestDraft {
        id: None,
        name: None,
        method: method.to_owned(),
        url: url.to_owned(),
        query: vec![],
        headers: vec![],
        body_kind: BodyKind::None,
        body: String::new(),
        form_fields: vec![],
        hooks: RequestHooks::default(),
        timeout_ms: 5_000,
        base_revision: None,
        auth_mode: None,

        auth_ref: None,
        path_params: vec![],
        multipart_fields: vec![],
        body_file_name: None,
        graphql_variables: String::new(),
        graphql_operation_name: None,
        variables: vec![],
        network: None,
    }
}

async fn execute_to_terminal(
    app: &Application,
    request: RequestDraft,
) -> (ExecutionId, Vec<ExecutionEvent>) {
    let (sender, mut receiver) = mpsc::unbounded_channel();
    let sink: Arc<dyn EventSink> = Arc::new(ChannelSink { sender });
    let execution_id = app.request_execute(request, sink).await.unwrap();
    let mut events = Vec::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(10), receiver.recv())
            .await
            .expect("timed out waiting for execution event")
            .expect("event channel closed before terminal");
        let terminal = matches!(
            event.kind,
            ExecutionEventKind::Completed { .. }
                | ExecutionEventKind::Failed { .. }
                | ExecutionEventKind::Cancelled { .. }
        );
        events.push(event);
        if terminal {
            return (execution_id, events);
        }
    }
}

struct EmptyIndex;

impl BlobReferenceIndex for EmptyIndex {
    fn referenced_blob_refs(&self) -> Result<BTreeSet<String>, AppError> {
        Ok(BTreeSet::new())
    }
}

struct FailingIndex;

impl BlobReferenceIndex for FailingIndex {
    fn referenced_blob_refs(&self) -> Result<BTreeSet<String>, AppError> {
        Err(AppError::storage("history unavailable"))
    }
}

fn yaml_snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut snapshot = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if entry.file_type().unwrap().is_dir() {
                if entry.file_name() != ".apix" {
                    stack.push(path);
                }
            } else if path.extension().and_then(|ext| ext.to_str()) == Some("yaml") {
                snapshot.insert(path.clone(), fs::read(&path).unwrap());
            }
        }
    }
    snapshot
}

#[tokio::test]
async fn startup_cleanup_removes_stale_temps_and_unreferenced_blobs_but_keeps_referenced_ones() {
    let (addr, _server) = apix_test_server::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{addr}");
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let state_root = workspace_root.join(".apix");

    let composed = compose_with_report(workspace_root.clone()).unwrap();
    assert_eq!(
        composed.startup_report.instance_lock,
        InstanceLockState::Acquired
    );
    assert!(composed.startup_report.errors.is_empty());
    assert!(composed.startup_report.removed_temp_files.is_empty());
    assert!(composed.startup_report.removed_orphan_blobs.is_empty());

    let app = composed.application;
    app.workspace_open().await.unwrap();
    let (execution_id, events) =
        execute_to_terminal(&app, draft("GET", &format!("{base}/large?bytes=200000"))).await;
    assert!(matches!(
        events.last().unwrap().kind,
        ExecutionEventKind::Completed {
            status_code: 200,
            body_size_bytes: 200_000,
            ..
        }
    ));
    let item = app
        .history_list(None, Some(10))
        .await
        .unwrap()
        .items
        .into_iter()
        .find(|item| item.execution_id == execution_id)
        .unwrap();
    let blob_ref = item
        .blob_ref
        .clone()
        .expect("completed execution must reference a body blob");
    let referenced_blob = state_root.join("blobs").join(&blob_ref);
    assert!(referenced_blob.exists());
    let slice_before = app
        .execution_read_body(&execution_id, 65_536, 65_536)
        .await
        .unwrap();
    assert_eq!(slice_before.data.len(), 65_536);

    // Drop the application so the instance lock is released before the next startup cleanup.
    drop(app);

    let blobs_dir = state_root.join("blobs").join("executions");
    let requests_dir = workspace_root
        .join("collections")
        .join("col-default")
        .join("requests");
    let stale_root_tmp = workspace_root.join(format!(".apix.yaml.{HEX}.tmp"));
    let stale_nested_tmp = requests_dir.join(format!(".req-stale.yaml.{HEX}.tmp"));
    let stale_parent_tmp = temp.path().join(format!(".app-data.{HEX}.tmp"));
    for path in [&stale_root_tmp, &stale_nested_tmp, &stale_parent_tmp] {
        fs::write(path, b"stale temp").unwrap();
    }
    let keep_user_files = [
        workspace_root.join("notes.tmp"),
        workspace_root.join(".hidden.tmp"),
        workspace_root.join(format!(".foo.{HEX}.tmp.txt")),
        workspace_root.join(format!("user.{HEX}.tmp")),
        workspace_root.join(format!(".upper.{}.tmp", HEX.to_uppercase())),
        blobs_dir.join("notes.bin"),
        blobs_dir.join("exec-bad.name.bin"),
    ];
    for path in &keep_user_files {
        fs::write(path, b"user file").unwrap();
    }
    let orphan_blob = blobs_dir.join("exec-orphan0001.bin");
    fs::write(&orphan_blob, b"orphan body").unwrap();

    let composed2 = compose_with_report(workspace_root.clone()).unwrap();
    let report = &composed2.startup_report;
    assert_eq!(report.instance_lock, InstanceLockState::Acquired);
    assert!(
        report.errors.is_empty(),
        "cleanup errors: {:?}",
        report.errors
    );
    assert_eq!(report.scanned_roots.len(), 2, "{:?}", report.scanned_roots);
    assert!(report.scanned_roots.contains(&workspace_root));
    assert!(report.scanned_roots.contains(&temp.path().to_path_buf()));
    for path in [&stale_root_tmp, &stale_nested_tmp, &stale_parent_tmp] {
        assert!(
            report.removed_temp_files.contains(path),
            "expected {path:?} removed, got {:?}",
            report.removed_temp_files
        );
        assert!(!path.exists(), "stale temp still exists: {path:?}");
    }
    for path in &keep_user_files {
        assert!(path.exists(), "unrelated file was deleted: {path:?}");
    }
    assert_eq!(
        report.removed_orphan_blobs,
        vec!["executions/exec-orphan0001.bin".to_owned()]
    );
    assert!(!orphan_blob.exists());
    assert!(
        referenced_blob.exists(),
        "history-referenced blob must be preserved"
    );

    // History body remains readable by range after cleanup.
    let app2 = composed2.application;
    app2.workspace_open().await.unwrap();
    let slice_after = app2
        .execution_read_body(&execution_id, 65_536, 65_536)
        .await
        .unwrap();
    assert_eq!(slice_after.data, slice_before.data);
    assert!(!slice_after.eof);
    let last = app2
        .execution_read_body(&execution_id, 200_000 - 65_536, 65_536)
        .await
        .unwrap();
    assert_eq!(last.data.len(), 65_536);
    assert!(last.eof);
    drop(app2);

    // A second startup cleanup pass is idempotent and removes nothing more.
    let composed3 = compose_with_report(workspace_root.clone()).unwrap();
    assert_eq!(
        composed3.startup_report.instance_lock,
        InstanceLockState::Acquired
    );
    assert!(composed3.startup_report.removed_temp_files.is_empty());
    assert!(composed3.startup_report.removed_orphan_blobs.is_empty());
    assert!(composed3.startup_report.errors.is_empty());
    assert!(referenced_blob.exists());
}

#[tokio::test]
async fn busy_instance_lock_skips_destructive_cleanup_but_normal_work_continues() {
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let state_root = workspace_root.join(".apix");
    fs::create_dir_all(state_root.join("blobs").join("executions")).unwrap();
    let requests_dir = workspace_root
        .join("collections")
        .join("col-default")
        .join("requests");
    fs::create_dir_all(&requests_dir).unwrap();

    let stale_root_tmp = workspace_root.join(format!(".apix.yaml.{HEX}.tmp"));
    let stale_nested_tmp = requests_dir.join(format!(".req.yaml.{HEX}.tmp"));
    let stale_parent_tmp = temp.path().join(format!(".app-data.{HEX}.tmp"));
    for path in [&stale_root_tmp, &stale_nested_tmp, &stale_parent_tmp] {
        fs::write(path, b"stale temp").unwrap();
    }
    let orphan_blob = state_root
        .join("blobs")
        .join("executions")
        .join("exec-orphan0001.bin");
    fs::write(&orphan_blob, b"orphan body").unwrap();

    // Simulate another live APIX instance holding the app-data instance lock.
    let held = InstanceLock::try_acquire(&state_root)
        .unwrap()
        .expect("first instance lock acquisition succeeds");
    assert!(InstanceLock::try_acquire(&state_root).unwrap().is_none());

    let history = SqliteHistoryRepository::open(state_root.join("apix.sqlite3")).unwrap();
    let outcome = run_startup_cleanup(&workspace_root, &history);
    assert_eq!(outcome.report.instance_lock, InstanceLockState::Busy);
    assert!(outcome.instance_lock.is_none());
    assert!(outcome.report.removed_temp_files.is_empty());
    assert!(outcome.report.removed_orphan_blobs.is_empty());
    assert!(outcome.report.errors.is_empty());
    assert!(stale_root_tmp.exists());
    assert!(stale_nested_tmp.exists());
    assert!(stale_parent_tmp.exists());
    assert!(orphan_blob.exists());
    drop(history);

    // Composing with the lock busy still yields a working application and skips startup cleanup.
    let composed = compose_with_report(workspace_root.clone()).unwrap();
    assert_eq!(
        composed.startup_report.instance_lock,
        InstanceLockState::Busy
    );
    assert!(composed.startup_report.removed_temp_files.is_empty());
    assert!(composed.startup_report.removed_orphan_blobs.is_empty());
    assert!(stale_root_tmp.exists());
    assert!(stale_nested_tmp.exists());
    assert!(stale_parent_tmp.exists());
    assert!(orphan_blob.exists());

    // Normal work continues while another instance is active.
    composed.application.workspace_open().await.unwrap();
    // Startup-level destructive cleanup (app-data temp scan and orphan blob reclamation) was
    // skipped. (`workspace_open` still performs its own A2 workspace temp cleanup under
    // workspace.lock; that workspace-scoped pass is documented separately.)
    assert!(
        stale_parent_tmp.exists() && orphan_blob.exists(),
        "app-data destructive cleanup must be skipped while another instance holds the lock"
    );
    drop(composed.application);
    assert!(stale_parent_tmp.exists() && orphan_blob.exists());

    drop(held);
    // Ensure workspace-level stale temp files exist again for the post-release cleanup check.
    for path in [&stale_root_tmp, &stale_nested_tmp] {
        fs::write(path, b"stale temp").unwrap();
    }
    let composed2 = compose_with_report(workspace_root.clone()).unwrap();
    assert_eq!(
        composed2.startup_report.instance_lock,
        InstanceLockState::Acquired
    );
    assert!(composed2
        .startup_report
        .removed_temp_files
        .contains(&stale_root_tmp));
    assert!(composed2
        .startup_report
        .removed_temp_files
        .contains(&stale_nested_tmp));
    assert!(composed2
        .startup_report
        .removed_temp_files
        .contains(&stale_parent_tmp));
    assert_eq!(
        composed2.startup_report.removed_orphan_blobs,
        vec!["executions/exec-orphan0001.bin".to_owned()]
    );
    assert!(!stale_root_tmp.exists());
    assert!(!stale_nested_tmp.exists());
    assert!(!stale_parent_tmp.exists());
    assert!(!orphan_blob.exists());
}

#[test]
fn lock_directory_failure_is_reported_without_panicking_or_deleting() {
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    fs::create_dir_all(&workspace_root).unwrap();
    let blocker = workspace_root.join(".apix");
    fs::write(&blocker, b"not a directory").unwrap();
    let stale_tmp = workspace_root.join(format!(".apix.yaml.{HEX}.tmp"));
    fs::write(&stale_tmp, b"stale temp").unwrap();

    let outcome = run_startup_cleanup(&workspace_root, &EmptyIndex);
    assert_eq!(outcome.report.instance_lock, InstanceLockState::Error);
    assert!(outcome.instance_lock.is_none());
    assert!(
        outcome
            .report
            .errors
            .iter()
            .any(|error| error.contains("instance lock unavailable")),
        "errors: {:?}",
        outcome.report.errors
    );
    assert!(outcome.report.removed_temp_files.is_empty());
    assert!(outcome.report.removed_orphan_blobs.is_empty());
    assert_eq!(fs::read(&blocker).unwrap(), b"not a directory");
    assert!(stale_tmp.exists());
}

#[test]
fn unavailable_history_references_leave_all_blobs_untouched() {
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let state_root = workspace_root.join(".apix");
    let blobs_dir = state_root.join("blobs").join("executions");
    fs::create_dir_all(&blobs_dir).unwrap();
    let orphan_blob = blobs_dir.join("exec-orphan0001.bin");
    fs::write(&orphan_blob, b"orphan body").unwrap();

    let outcome = run_startup_cleanup(&workspace_root, &FailingIndex);
    assert_eq!(outcome.report.instance_lock, InstanceLockState::Acquired);
    assert!(
        outcome
            .report
            .errors
            .iter()
            .any(|error| error.contains("history blob references unavailable")),
        "errors: {:?}",
        outcome.report.errors
    );
    assert!(outcome.report.removed_orphan_blobs.is_empty());
    assert!(
        orphan_blob.exists(),
        "blobs must not be deleted if references are unknown"
    );
}

#[tokio::test]
async fn orphan_blobs_are_cleaned_after_sqlite_deleted_and_workspace_yaml_is_untouched() {
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let state_root = workspace_root.join(".apix");
    let app = compose_with_report(workspace_root.clone())
        .unwrap()
        .application;
    let view = app.workspace_open().await.unwrap();
    let saved = app
        .request_save(draft("GET", "http://127.0.0.1:1/yaml-untouched"))
        .await
        .unwrap();
    assert_eq!(saved.url, "http://127.0.0.1:1/yaml-untouched");
    drop(app);

    let yaml_before = yaml_snapshot(&workspace_root);
    assert!(yaml_before.contains_key(&workspace_root.join("apix.yaml")));
    assert!(
        yaml_before.len() >= 3,
        "expected workspace+collection+request: {:?}",
        yaml_before.keys().collect::<Vec<_>>()
    );

    // Remove the history database entirely; blobs become unreferenced orphans.
    for name in ["apix.sqlite3", "apix.sqlite3-wal", "apix.sqlite3-shm"] {
        match fs::remove_file(state_root.join(name)) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => panic!("failed to remove {name}: {error}"),
        }
    }
    let orphan_blob = state_root
        .join("blobs")
        .join("executions")
        .join("exec-orphan0001.bin");
    fs::write(&orphan_blob, b"orphan body").unwrap();
    let stale_tmp = workspace_root.join(format!(".apix.yaml.{HEX}.tmp"));
    fs::write(&stale_tmp, b"stale temp").unwrap();

    let composed = compose_with_report(workspace_root.clone()).unwrap();
    let report = &composed.startup_report;
    assert_eq!(report.instance_lock, InstanceLockState::Acquired);
    assert!(report.errors.is_empty(), "errors: {:?}", report.errors);
    assert_eq!(
        report.removed_orphan_blobs,
        vec!["executions/exec-orphan0001.bin".to_owned()]
    );
    assert!(report.removed_temp_files.contains(&stale_tmp));
    assert!(!orphan_blob.exists());
    assert!(!stale_tmp.exists());

    // Workspace YAML files are byte-for-byte untouched and still open/save normally.
    let yaml_after = yaml_snapshot(&workspace_root);
    assert_eq!(yaml_after, yaml_before);
    let reopened = composed.application.workspace_open().await.unwrap();
    assert_eq!(reopened.workspace_id, view.workspace_id);
    assert!(reopened
        .requests
        .iter()
        .any(|summary| summary.id == saved.id));
    assert!(composed
        .application
        .history_list(None, Some(10))
        .await
        .unwrap()
        .items
        .is_empty());
    let edited = composed
        .application
        .request_save(RequestDraft {
            id: Some(saved.id.clone()),
            name: None,
            method: "GET".to_owned(),
            url: "http://127.0.0.1:1/yaml-still-writable".to_owned(),
            query: vec![],
            headers: vec![],
            body_kind: BodyKind::None,
            body: String::new(),
            form_fields: vec![],
            hooks: RequestHooks::default(),
            timeout_ms: 5_000,
            base_revision: Some(saved.revision.clone()),
            auth_mode: None,

            auth_ref: None,
            path_params: vec![],
            multipart_fields: vec![],
            body_file_name: None,
            graphql_variables: String::new(),
            graphql_operation_name: None,
            variables: vec![],
            network: None,
        })
        .await
        .unwrap();
    assert_eq!(edited.url, "http://127.0.0.1:1/yaml-still-writable");
}

#[cfg(windows)]
#[tokio::test]
async fn undeletable_stale_temp_is_reported_without_blocking_startup() {
    use std::os::windows::fs::OpenOptionsExt;

    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    fs::create_dir_all(&workspace_root).unwrap();
    let stale_tmp = workspace_root.join(format!(".apix.yaml.{HEX}.tmp"));
    fs::write(&stale_tmp, b"locked stale temp").unwrap();
    // Deny sharing (including delete) on Windows so cleanup's remove_file fails.
    let locked = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(0)
        .open(&stale_tmp)
        .unwrap();

    let composed = compose_with_report(workspace_root.clone())
        .expect("cleanup failure must never fail application startup");
    assert_eq!(
        composed.startup_report.instance_lock,
        InstanceLockState::Acquired
    );
    assert!(
        composed
            .startup_report
            .errors
            .iter()
            .any(|error| error.contains("stale temp file could not be removed")),
        "errors: {:?}",
        composed.startup_report.errors
    );
    assert!(composed.startup_report.removed_temp_files.is_empty());
    assert!(stale_tmp.exists());
    // Startup continues normally even though cleanup recorded an error.
    let view = composed.application.workspace_open().await.unwrap();
    assert!(!view.collections.is_empty());
    drop(composed.application);
    drop(locked);

    let composed2 = compose_with_report(workspace_root).unwrap();
    assert_eq!(
        composed2.startup_report.instance_lock,
        InstanceLockState::Acquired
    );
    assert!(composed2.startup_report.errors.is_empty());
    assert!(composed2
        .startup_report
        .removed_temp_files
        .contains(&stale_tmp));
    assert!(!stale_tmp.exists());
}
