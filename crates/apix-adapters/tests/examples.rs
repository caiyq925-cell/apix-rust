use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use apix_adapters::compose_with_keychain;
use apix_adapters::keychain::MemoryKeychain;
use apix_core::application::Application;
use apix_core::domain::{
    error_codes, limits, AuthConfigCreate, AuthConfigSpec, BodyKind, EnvironmentDraft,
    EnvironmentId, EnvironmentVariable, KeyValue, RequestDraft, RequestHooks, SavedExampleDraft,
    SavedExampleRequest, SavedExampleResponse, SavedResponseHeader, WorkspaceView,
};
use tempfile::TempDir;

fn draft(method: &str, url: &str) -> RequestDraft {
    RequestDraft {
        id: None,
        name: None,
        method: method.to_owned(),
        url: url.to_owned(),
        query: vec![],
        headers: vec![KeyValue::enabled("Accept", "application/json")],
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

fn snapshot(request: &str) -> SavedExampleRequest {
    SavedExampleRequest {
        method: "POST".into(),
        url: request.into(),
        query: vec![KeyValue::enabled("q", "1")],
        headers: vec![KeyValue::enabled("Accept", "application/json")],
        body_kind: BodyKind::Json,
        body: "{\"user\":\"demo\"}".into(),
        form_fields: vec![],
        pre_request_script: None,
        post_response_script: None,
        timeout_ms: 5_000,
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

fn response_with_sensitive_headers() -> SavedExampleResponse {
    SavedExampleResponse {
        status: 200,
        headers: vec![
            SavedResponseHeader {
                key: "Content-Type".into(),
                value: "application/json".into(),
            },
            SavedResponseHeader {
                key: "Set-Cookie".into(),
                value: "session=super-secret".into(),
            },
            SavedResponseHeader {
                key: "X-Api-Key".into(),
                value: "key-secret".into(),
            },
        ],
        body: "{\"ok\":true,\"userId\":1001}".into(),
        body_truncated: false,
        body_invalid_utf8: false,
        body_bytes: 42,
        duration_ms: Some(8),
    }
}

fn example_draft(
    request_id: &str,
    name: &str,
    request: SavedExampleRequest,
    response: Option<SavedExampleResponse>,
) -> SavedExampleDraft {
    SavedExampleDraft {
        id: None,
        request_id: request_id.to_owned(),
        name: name.to_owned(),
        request,
        response,
        base_revision: None,
    }
}

async fn app_at(root: &Path) -> Application {
    compose_with_keychain(root.to_path_buf(), Arc::new(MemoryKeychain::default())).unwrap()
}

fn first_request_id(view: &WorkspaceView) -> String {
    view.requests[0].id.0.clone()
}

fn examples_dir(root: &Path, request_id: &str) -> PathBuf {
    root.join("collections")
        .join("col-default")
        .join("requests")
        .join(request_id)
        .join("examples")
}

fn request_file(root: &Path, request_id: &str) -> PathBuf {
    root.join("collections")
        .join("col-default")
        .join("requests")
        .join(format!("{request_id}.yaml"))
}

fn collection_file(root: &Path) -> PathBuf {
    root.join("collections")
        .join("col-default")
        .join("collection.yaml")
}

fn tree_snapshot(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    fn visit(base: &Path, current: &Path, output: &mut Vec<(PathBuf, Vec<u8>)>) {
        let Ok(entries) = fs::read_dir(current) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if let Ok(file_type) = entry.file_type() {
                if file_type.is_dir() {
                    visit(base, &path, output);
                } else {
                    output.push((
                        path.strip_prefix(base).unwrap().to_path_buf(),
                        fs::read(&path).unwrap_or_default(),
                    ));
                }
            }
        }
    }
    let mut output = Vec::new();
    // Ignore `.apix/` runtime state; only workspace YAML bytes matter here.
    for entry in fs::read_dir(root).unwrap().flatten() {
        if entry.file_name() == ".apix" {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            visit(root, &path, &mut output);
        } else {
            output.push((
                path.strip_prefix(root).unwrap().to_path_buf(),
                fs::read(&path).unwrap_or_default(),
            ));
        }
    }
    output.sort_by(|left, right| left.0.cmp(&right.0));
    output
}

fn journal_path(root: &Path) -> PathBuf {
    root.join(".apix").join("pending-tx.json")
}

fn write_delete_request_journal(root: &Path, request_id: &str) {
    let record = format!(
        "{{\"version\":1,\"kind\":\"deleteRequest\",\"requestId\":\"{request_id}\",\"collectionId\":\"col-default\"}}"
    );
    fs::write(journal_path(root), record).unwrap();
}

fn remove_request_reference(root: &Path, request_id: &str) {
    let path = collection_file(root);
    let raw = fs::read_to_string(&path).unwrap();
    let mut value: serde_yaml_ng::Value = serde_yaml_ng::from_str(&raw).unwrap();
    if let Some(nodes) = value
        .get_mut("nodes")
        .and_then(|nodes| nodes.as_sequence_mut())
    {
        nodes.retain(|node| {
            node.get("kind").and_then(|kind| kind.as_str()) != Some("request")
                || node.get("requestId").and_then(|id| id.as_str()) != Some(request_id)
        });
    }
    fs::write(&path, serde_yaml_ng::to_string(&value).unwrap()).unwrap();
}

/// Blocks deleting `path` (and therefore its parent directory removal) until dropped.
struct BlockDeletion {
    #[cfg(windows)]
    _file: fs::File,
    #[cfg(unix)]
    directory: PathBuf,
}

#[cfg(windows)]
fn block_deletion(path: &Path) -> BlockDeletion {
    use std::os::windows::fs::OpenOptionsExt;
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(0)
        .open(path)
        .unwrap();
    BlockDeletion { _file: file }
}

#[cfg(unix)]
fn block_deletion(path: &Path) -> BlockDeletion {
    use std::os::unix::fs::PermissionsExt;
    let directory = path.parent().unwrap().to_path_buf();
    let mut permissions = fs::metadata(&directory).unwrap().permissions();
    permissions.set_mode(0o555);
    fs::set_permissions(&directory, permissions).unwrap();
    BlockDeletion { directory }
}

#[cfg(unix)]
impl Drop for BlockDeletion {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(metadata) = fs::metadata(&self.directory) {
            let mut permissions = metadata.permissions();
            permissions.set_mode(0o755);
            let _ = fs::set_permissions(&self.directory, permissions);
        }
    }
}

#[tokio::test]
async fn legacy_workspace_without_examples_returns_empty_and_never_creates_or_rewrites() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let view = app.workspace_open().await.unwrap();
    let request_id = first_request_id(&view);
    assert!(!examples_dir(&root, &request_id).exists());
    let before = tree_snapshot(&root);
    let request_before = fs::read(request_file(&root, &request_id)).unwrap();

    let list = app.example_list(&request_id).await.unwrap();
    assert_eq!(list.request_id, request_id);
    assert!(list.examples.is_empty());
    assert!(!examples_dir(&root, &request_id).exists());
    assert!(!root
        .join("collections/col-default/requests")
        .join(&request_id)
        .exists());
    assert_eq!(tree_snapshot(&root), before);
    assert_eq!(
        fs::read(request_file(&root, &request_id)).unwrap(),
        request_before
    );

    let missing = app
        .example_load(&request_id, "ex-ffffffffffffffffffffffffffffffff")
        .await
        .unwrap_err();
    assert_eq!(missing.code, error_codes::EXAMPLE_NOT_FOUND);
    assert_eq!(missing.message, "Saved example was not found");
    assert!(!missing.retryable);

    let bad_example = app.example_load(&request_id, "bad-id").await.unwrap_err();
    assert_eq!(bad_example.code, error_codes::INVALID_INPUT);
    assert_eq!(bad_example.field_errors[0].field, "exampleId");

    let bad_request = app.example_list("bad/id").await.unwrap_err();
    assert_eq!(bad_request.code, error_codes::INVALID_INPUT);
    assert_eq!(bad_request.field_errors[0].field, "requestId");

    let unknown_request = app
        .example_list("req-ffffffffffffffffffffffffffffffff")
        .await
        .unwrap_err();
    assert_eq!(unknown_request.code, error_codes::REQUEST_NOT_FOUND);

    let unknown_delete = app
        .example_delete(&request_id, "ex-ffffffffffffffffffffffffffffffff")
        .await
        .unwrap_err();
    assert_eq!(unknown_delete.code, error_codes::EXAMPLE_NOT_FOUND);
    assert!(!examples_dir(&root, &request_id).exists());
    assert_eq!(tree_snapshot(&root), before);
}

#[tokio::test]
async fn example_crud_order_rename_copy_delete_and_redaction_roundtrip() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let view = app.workspace_open().await.unwrap();
    let request_id = first_request_id(&view);

    let request_snapshot = snapshot("http://127.0.0.1:8787/login");
    let first = app
        .example_save(example_draft(
            &request_id,
            "  Login success  ",
            request_snapshot.clone(),
            Some(response_with_sensitive_headers()),
        ))
        .await
        .unwrap();
    assert_eq!(first.name, "Login success");
    assert_eq!(first.order, 1);
    assert!(first.id.starts_with("ex-") && first.id.len() == 35);
    assert!(
        first.revision.starts_with("rev-") && apix_core::domain::is_safe_revision(&first.revision)
    );
    assert_eq!(first.request.method, "POST");
    assert_eq!(
        first.response.as_ref().unwrap().headers[1].value,
        "[REDACTED]"
    );
    assert_eq!(
        first.response.as_ref().unwrap().headers[2].value,
        "[REDACTED]"
    );
    assert_eq!(
        first.response.as_ref().unwrap().headers[0].value,
        "application/json"
    );
    let first_path = examples_dir(&root, &request_id).join(format!("{}.yaml", first.id));
    assert!(first_path.exists());
    let stored = fs::read_to_string(&first_path).unwrap();
    assert!(stored.contains("formatVersion: 1"));
    assert!(stored.contains(&format!("id: {}", first.id)));
    assert!(stored.contains(&format!("requestId: {request_id}")));
    assert!(stored.contains(&format!("revision: {}", first.revision)));
    assert!(stored.contains("order: 1"));
    assert!(!stored.contains("super-secret"));
    assert!(!stored.contains("key-secret"));
    assert!(stored.contains("[REDACTED]"));
    assert!(stored.contains("bodyBytes: '42'"));
    assert!(stored.contains("durationMs: '8'"));

    // Request-only example, duplicates names allowed.
    let second = app
        .example_save(example_draft(
            &request_id,
            "Login success",
            request_snapshot.clone(),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(second.order, 2);
    assert!(second.response.is_none());
    let second_path = examples_dir(&root, &request_id).join(format!("{}.yaml", second.id));
    assert!(fs::read_to_string(&second_path)
        .unwrap()
        .contains("response: null"));

    let third = app
        .example_save(example_draft(
            &request_id,
            "Login error",
            request_snapshot.clone(),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(third.order, 3);

    // Non-YAML files in examples/ are ignored.
    fs::write(
        examples_dir(&root, &request_id).join("notes.txt"),
        "ignore me",
    )
    .unwrap();

    let list = app.example_list(&request_id).await.unwrap();
    assert_eq!(list.request_id, request_id);
    let ids: Vec<&str> = list.examples.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![first.id.as_str(), second.id.as_str(), third.id.as_str()]
    );
    assert_eq!(list.examples[0].response_status, Some(200));
    assert_eq!(list.examples[1].response_status, None);
    assert_eq!(list.examples[0].order, 1);
    fs::remove_file(examples_dir(&root, &request_id).join("notes.txt")).unwrap();

    let loaded = app.example_load(&request_id, &first.id).await.unwrap();
    assert_eq!(loaded.request, request_snapshot);
    assert_eq!(loaded.response.as_ref().unwrap().body_bytes, 42);
    assert_eq!(loaded.response.as_ref().unwrap().duration_ms, Some(8));
    assert_eq!(loaded.response.as_ref().unwrap().status, 200);

    // Rename via load -> save preserves request, response and order; advances revision.
    let renamed = app
        .example_save(SavedExampleDraft {
            id: Some(first.id.clone()),
            request_id: request_id.clone(),
            name: "Renamed example".into(),
            request: loaded.request.clone(),
            response: loaded.response.clone(),
            base_revision: Some(loaded.revision.clone()),
        })
        .await
        .unwrap();
    assert_eq!(renamed.id, first.id);
    assert_eq!(renamed.order, 1);
    assert_eq!(renamed.name, "Renamed example");
    assert_ne!(renamed.revision, first.revision);
    assert_eq!(renamed.request, loaded.request);
    assert_eq!(renamed.response, loaded.response);

    // Copy: new id, end order, same request + redacted response.
    let copy = app
        .example_save(SavedExampleDraft {
            id: None,
            request_id: request_id.clone(),
            name: "Renamed example (copy)".into(),
            request: renamed.request.clone(),
            response: renamed.response.clone(),
            base_revision: None,
        })
        .await
        .unwrap();
    assert_ne!(copy.id, renamed.id);
    assert_eq!(copy.order, 4);
    assert_eq!(copy.request, renamed.request);
    assert_eq!(copy.response, renamed.response);

    // Stale baseRevision conflicts and writes no bytes.
    let file_before = fs::read(&first_path).unwrap();
    let stale = app
        .example_save(SavedExampleDraft {
            id: Some(first.id.clone()),
            request_id: request_id.clone(),
            name: "Stale".into(),
            request: renamed.request.clone(),
            response: None,
            base_revision: Some(first.revision.clone()),
        })
        .await
        .unwrap_err();
    assert_eq!(stale.code, error_codes::SAVE_CONFLICT);
    assert_eq!(
        stale.details.get("currentRevision").map(String::as_str),
        Some(renamed.revision.as_str())
    );
    assert_eq!(fs::read(&first_path).unwrap(), file_before);

    // Delete second example: sorted list without it; base request YAML untouched.
    let request_before = fs::read(request_file(&root, &request_id)).unwrap();
    let after_delete = app.example_delete(&request_id, &second.id).await.unwrap();
    assert_eq!(
        after_delete
            .examples
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        vec![first.id.as_str(), third.id.as_str(), copy.id.as_str()]
    );
    assert!(!examples_dir(&root, &request_id)
        .join(format!("{}.yaml", second.id))
        .exists());
    assert_eq!(
        fs::read(request_file(&root, &request_id)).unwrap(),
        request_before
    );

    // Delete all: list empty, request file intact, examples dir cleaned up.
    for id in [&first.id, &third.id, &copy.id] {
        app.example_delete(&request_id, id).await.unwrap();
    }
    let empty = app.example_list(&request_id).await.unwrap();
    assert!(empty.examples.is_empty());
    assert!(request_file(&root, &request_id).exists());
    assert!(!examples_dir(&root, &request_id).exists());

    // No SQLite history or Blob side effects.
    let history = app.history_list(None, Some(50)).await.unwrap();
    assert!(history.items.is_empty());
    let blob_dir = root.join(".apix/blobs/executions");
    let blob_entries = fs::read_dir(&blob_dir).map(|dir| dir.count()).unwrap_or(0);
    assert_eq!(blob_entries, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_example_updates_with_same_base_revision_allow_exactly_one_winner() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let view = app.workspace_open().await.unwrap();
    let request_id = first_request_id(&view);
    let created = app
        .example_save(example_draft(
            &request_id,
            "Initial",
            snapshot("http://127.0.0.1:8787/one"),
            None,
        ))
        .await
        .unwrap();
    let path = examples_dir(&root, &request_id).join(format!("{}.yaml", created.id));

    let left = app.clone();
    let right = app.clone();
    let request_left = request_id.clone();
    let request_right = request_id.clone();
    let id_left = created.id.clone();
    let id_right = created.id.clone();
    let revision_left = created.revision.clone();
    let revision_right = created.revision.clone();
    let (left_result, right_result) = tokio::join!(
        tokio::spawn(async move {
            left.example_save(SavedExampleDraft {
                id: Some(id_left),
                request_id: request_left,
                name: "Winner A".into(),
                request: snapshot("http://127.0.0.1:8787/a"),
                response: None,
                base_revision: Some(revision_left),
            })
            .await
        }),
        tokio::spawn(async move {
            right
                .example_save(SavedExampleDraft {
                    id: Some(id_right),
                    request_id: request_right,
                    name: "Winner B".into(),
                    request: snapshot("http://127.0.0.1:8787/b"),
                    response: None,
                    base_revision: Some(revision_right),
                })
                .await
        })
    );
    let left_result = left_result.unwrap();
    let right_result = right_result.unwrap();
    let successes = [&left_result, &right_result]
        .iter()
        .filter(|result| result.is_ok())
        .count();
    assert_eq!(successes, 1, "exactly one concurrent update must win");
    let (winner, loser) = match (left_result, right_result) {
        (Ok(winner), Err(error)) | (Err(error), Ok(winner)) => (winner, error),
        _ => unreachable!("exactly one result must be ok"),
    };
    assert_eq!(loser.code, error_codes::SAVE_CONFLICT);
    assert_eq!(
        loser.details.get("currentRevision").map(String::as_str),
        Some(winner.revision.as_str())
    );
    let on_disk = fs::read_to_string(&path).unwrap();
    assert!(on_disk.contains(&format!("revision: {}", winner.revision)));
    assert!(on_disk.contains(&format!("name: {}", winner.name)));

    let stale = app
        .example_save(SavedExampleDraft {
            id: Some(created.id.clone()),
            request_id: request_id.clone(),
            name: "Stale".into(),
            request: snapshot("http://127.0.0.1:8787/stale"),
            response: None,
            base_revision: Some(created.revision.clone()),
        })
        .await
        .unwrap_err();
    assert_eq!(stale.code, error_codes::SAVE_CONFLICT);
    assert_eq!(
        stale.details.get("currentRevision").map(String::as_str),
        Some(winner.revision.as_str())
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), on_disk);
}

#[tokio::test]
async fn example_validation_matches_request_save_and_enforces_limits() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let view = app.workspace_open().await.unwrap();
    let request_id = first_request_id(&view);

    // Invalid request snapshot fields.
    let mut bad_url = snapshot("not-a-url");
    bad_url.method = "post".into();
    let error = app
        .example_save(example_draft(&request_id, "Bad", bad_url, None))
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert!(error.field_errors.iter().any(|issue| issue.field == "url"));

    let mut bad_json = snapshot("http://127.0.0.1:8787/ok");
    bad_json.body = "{not-json".into();
    let error = app
        .example_save(example_draft(&request_id, "Bad", bad_json, None))
        .await
        .unwrap_err();
    assert!(error.field_errors.iter().any(|issue| issue.field == "body"));

    let mut bad_timeout = snapshot("http://127.0.0.1:8787/ok");
    bad_timeout.timeout_ms = 0;
    let error = app
        .example_save(example_draft(&request_id, "Bad", bad_timeout, None))
        .await
        .unwrap_err();
    assert!(error
        .field_errors
        .iter()
        .any(|issue| issue.field == "timeoutMs"));

    // Method normalizes to uppercase on save.
    let mut lower = snapshot("http://127.0.0.1:8787/ok");
    lower.method = "post".into();
    let saved = app
        .example_save(example_draft(&request_id, "Lower", lower, None))
        .await
        .unwrap();
    assert_eq!(saved.request.method, "POST");

    // Name validation.
    for bad_name in ["   ", "bad\nname", &"a".repeat(129)] {
        let error = app
            .example_save(example_draft(
                &request_id,
                bad_name,
                snapshot("http://127.0.0.1:8787/ok"),
                None,
            ))
            .await
            .unwrap_err();
        assert_eq!(error.code, error_codes::INVALID_INPUT);
        assert_eq!(error.field_errors[0].field, "name");
    }

    // Response validation.
    let mut bad_status = response_with_sensitive_headers();
    bad_status.status = 600;
    let error = app
        .example_save(example_draft(
            &request_id,
            "Bad status",
            snapshot("http://127.0.0.1:8787/ok"),
            Some(bad_status),
        ))
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert_eq!(error.field_errors[0].field, "response.status");

    let mut bad_body = response_with_sensitive_headers();
    bad_body.body = "a".repeat(limits::MAX_EXAMPLE_RESPONSE_BODY_BYTES + 1);
    let error = app
        .example_save(example_draft(
            &request_id,
            "Bad body",
            snapshot("http://127.0.0.1:8787/ok"),
            Some(bad_body),
        ))
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert_eq!(error.field_errors[0].field, "response.body");

    // Create with baseRevision and update with missing/stale baseRevision.
    let create_with_base = app
        .example_save(SavedExampleDraft {
            id: None,
            request_id: request_id.clone(),
            name: "Base".into(),
            request: snapshot("http://127.0.0.1:8787/ok"),
            response: None,
            base_revision: Some("rev-0123456789abcdef0123456789abcdef".into()),
        })
        .await
        .unwrap_err();
    assert_eq!(create_with_base.code, error_codes::SAVE_CONFLICT);
    assert_eq!(
        create_with_base
            .details
            .get("currentRevision")
            .map(String::as_str),
        Some("null")
    );
    let update_missing_base = app
        .example_save(SavedExampleDraft {
            id: Some(saved.id.clone()),
            request_id: request_id.clone(),
            name: "No base".into(),
            request: saved.request.clone(),
            response: None,
            base_revision: None,
        })
        .await
        .unwrap_err();
    assert_eq!(update_missing_base.code, error_codes::SAVE_CONFLICT);
    assert_eq!(
        update_missing_base
            .details
            .get("currentRevision")
            .map(String::as_str),
        Some(saved.revision.as_str())
    );
    let missing_example = app
        .example_save(SavedExampleDraft {
            id: Some("ex-ffffffffffffffffffffffffffffffff".into()),
            request_id: request_id.clone(),
            name: "Missing".into(),
            request: saved.request.clone(),
            response: None,
            base_revision: Some("rev-0123456789abcdef0123456789abcdef".into()),
        })
        .await
        .unwrap_err();
    assert_eq!(missing_example.code, error_codes::EXAMPLE_NOT_FOUND);
    let missing_request = app
        .example_save(example_draft(
            "req-ffffffffffffffffffffffffffffffff",
            "Missing request",
            snapshot("http://127.0.0.1:8787/ok"),
            None,
        ))
        .await
        .unwrap_err();
    assert_eq!(missing_request.code, error_codes::REQUEST_NOT_FOUND);

    // Variable resolution validation: unresolved reference rejected; template stored raw.
    let mut templated = snapshot("http://{{host}}:8787/ok");
    templated.query = vec![];
    let error = app
        .example_save(example_draft(
            &request_id,
            "Missing var",
            templated.clone(),
            None,
        ))
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::VARIABLE_UNRESOLVED);
    let environments = app.environment_create("Test env".into()).await.unwrap();
    let active_id = environments.active_environment_id.clone().unwrap();
    let active = environments
        .environments
        .iter()
        .find(|env| env.id == active_id)
        .unwrap();
    app.environment_update(EnvironmentDraft {
        id: EnvironmentId(active_id.0.clone()),
        name: active.name.clone(),
        variables: vec![EnvironmentVariable::plain("host", "127.0.0.1", true)],
        base_revision: Some(active.revision.clone()),
    })
    .await
    .unwrap();
    let templated_saved = app
        .example_save(example_draft(&request_id, "Templated", templated, None))
        .await
        .unwrap();
    assert_eq!(templated_saved.request.url, "http://{{host}}:8787/ok");
    let templated_file =
        examples_dir(&root, &request_id).join(format!("{}.yaml", templated_saved.id));
    let stored_template = fs::read_to_string(&templated_file).unwrap();
    assert!(stored_template.contains("http://{{host}}:8787/ok"));
    assert!(!stored_template.contains("http://127.0.0.1:8787/ok"));

    // Auth reference existence and header conflict validation.
    let auth_list = app
        .auth_create(AuthConfigCreate {
            name: "Bearer".into(),
            spec: AuthConfigSpec::bearer(),
        })
        .await
        .unwrap();
    let auth_id = auth_list.auth_configs[0].config.id.0.clone();
    let mut missing_auth = snapshot("http://127.0.0.1:8787/ok");
    missing_auth.auth_ref = Some("auth-ffffffffffffffffffffffffffffffff".into());
    let error = app
        .example_save(example_draft(
            &request_id,
            "Missing auth",
            missing_auth,
            None,
        ))
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::AUTH_NOT_FOUND);
    let mut conflict = snapshot("http://127.0.0.1:8787/ok");
    conflict.auth_ref = Some(auth_id);
    conflict.headers = vec![KeyValue::enabled("Authorization", "Bearer manual")];
    let error = app
        .example_save(example_draft(&request_id, "Auth conflict", conflict, None))
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert!(error
        .field_errors
        .iter()
        .any(|issue| issue.field == "headers[0].value"));

    // Updating an example while changing requestId is rejected without writing.
    let other_request = app
        .request_save(draft("GET", "http://127.0.0.1:8787/other"))
        .await
        .unwrap()
        .id
        .0;
    let moved = app
        .example_save(SavedExampleDraft {
            id: Some(saved.id.clone()),
            request_id: other_request,
            name: "Moved".into(),
            request: saved.request.clone(),
            response: None,
            base_revision: Some(saved.revision.clone()),
        })
        .await
        .unwrap_err();
    assert_eq!(moved.code, error_codes::INVALID_INPUT);
    assert_eq!(moved.field_errors[0].field, "requestId");
    let original = app.example_load(&request_id, &saved.id).await.unwrap();
    assert_eq!(original.request, saved.request);
    assert_eq!(original.name, "Lower");
}

#[tokio::test]
async fn example_files_reject_unknown_fields_mismatches_and_invalid_snapshots() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let view = app.workspace_open().await.unwrap();
    let request_id = first_request_id(&view);
    let saved = app
        .example_save(example_draft(
            &request_id,
            "Base",
            snapshot("http://127.0.0.1:8787/ok"),
            Some(response_with_sensitive_headers()),
        ))
        .await
        .unwrap();
    let path = examples_dir(&root, &request_id).join(format!("{}.yaml", saved.id));
    let valid = fs::read_to_string(&path).unwrap();

    let other_request = app
        .request_save(draft("GET", "http://127.0.0.1:8787/other"))
        .await
        .unwrap()
        .id
        .0;
    let variants: Vec<(&str, String)> = vec![
        ("unknown top-level field", format!("{valid}extra: true\n")),
        (
            "unknown request field",
            valid.replace("  timeoutMs: 5000\n", "  timeoutMs: 5000\n  extra: 1\n"),
        ),
        (
            "unknown response field",
            valid.replace("  bodyBytes:", "  extra: 1\n  bodyBytes:"),
        ),
        (
            "requestId mismatch",
            valid.replace(
                &format!("requestId: {request_id}"),
                &format!("requestId: {other_request}"),
            ),
        ),
        (
            "id mismatch",
            valid.replace(
                &format!("id: {}", saved.id),
                "id: ex-00000000000000000000000000000000",
            ),
        ),
        (
            "invalid revision",
            valid.replace(
                &format!("revision: {}", saved.revision),
                "revision: rev-xyz",
            ),
        ),
        ("order zero", valid.replace("order: 1", "order: 0")),
        (
            "status out of range",
            valid.replace("status: 200", "status: 600"),
        ),
        (
            "body too large",
            valid.replace(
                &format!("body: '{}'", "{\"ok\":true,\"userId\":1001}"),
                &format!(
                    "body: '{}'",
                    "a".repeat(limits::MAX_EXAMPLE_RESPONSE_BODY_BYTES + 1)
                ),
            ),
        ),
        (
            "invalid bodyBytes",
            valid.replace("bodyBytes: '42'", "bodyBytes: '042'"),
        ),
        (
            "invalid durationMs",
            valid.replace("durationMs: '8'", "durationMs: '-1'"),
        ),
    ];
    for (label, content) in variants {
        assert_ne!(content, valid, "variant {label} must change the file");
        fs::write(&path, &content).unwrap();
        let before = fs::read(&path).unwrap();
        let list_error = app.example_list(&request_id).await.unwrap_err();
        assert_eq!(list_error.code, error_codes::STORAGE_ERROR, "{label}");
        let load_error = app.example_load(&request_id, &saved.id).await.unwrap_err();
        assert_eq!(load_error.code, error_codes::STORAGE_ERROR, "{label}");
        let delete_error = app
            .example_delete(&request_id, &saved.id)
            .await
            .unwrap_err();
        assert_eq!(delete_error.code, error_codes::STORAGE_ERROR, "{label}");
        assert_eq!(
            fs::read(&path).unwrap(),
            before,
            "{label} must not mutate the file"
        );
        fs::write(&path, &valid).unwrap();
    }
    assert_eq!(
        app.example_list(&request_id).await.unwrap().examples.len(),
        1
    );
}

#[tokio::test]
async fn example_order_ties_sort_by_id_and_limit_is_200() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let view = app.workspace_open().await.unwrap();
    let request_id = first_request_id(&view);
    let dir = examples_dir(&root, &request_id);
    fs::create_dir_all(&dir).unwrap();
    let make = |index: u32, order: u32| {
        let id = format!("ex-{index:032x}");
        let revision = format!("rev-{index:032x}");
        format!(
            "formatVersion: 1\nid: {id}\nrequestId: {request_id}\nrevision: {revision}\norder: {order}\nname: Example {index}\nrequest:\n  method: GET\n  url: http://127.0.0.1:8787/ok\n  query: []\n  headers: []\n  bodyKind: none\n  body: ''\n  formFields: []\n  preRequestScript: null\n  postResponseScript: null\n  timeoutMs: 5000\n  authRef: null\nresponse: null\n"
        )
    };
    fs::write(
        dir.join("ex-00000000000000000000000000000002.yaml"),
        make(2, 5),
    )
    .unwrap();
    fs::write(
        dir.join("ex-00000000000000000000000000000001.yaml"),
        make(1, 5),
    )
    .unwrap();
    let list = app.example_list(&request_id).await.unwrap();
    assert_eq!(
        list.examples
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        vec![
            "ex-00000000000000000000000000000001",
            "ex-00000000000000000000000000000002"
        ]
    );

    // Fill to the 200 limit with valid files; the next create is rejected without writing.
    for index in 3..=200u32 {
        let file = format!("ex-{index:032x}.yaml");
        fs::write(dir.join(file), make(index, index)).unwrap();
    }
    let list = app.example_list(&request_id).await.unwrap();
    assert_eq!(list.examples.len(), 200);
    let error = app
        .example_save(example_draft(
            &request_id,
            "Overflow",
            snapshot("http://127.0.0.1:8787/ok"),
            None,
        ))
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert_eq!(error.field_errors[0].field, "examples");
    assert_eq!(
        app.example_list(&request_id).await.unwrap().examples.len(),
        200
    );
}

#[tokio::test]
async fn deleting_request_cascades_examples_and_isolates_other_requests() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let view = app.workspace_open().await.unwrap();
    let first_request = first_request_id(&view);
    let second_request = app
        .request_save(draft("GET", "http://127.0.0.1:8787/two"))
        .await
        .unwrap()
        .id
        .0;

    let first_example = app
        .example_save(example_draft(
            &first_request,
            "First example",
            snapshot("http://127.0.0.1:8787/first"),
            None,
        ))
        .await
        .unwrap();
    let second_example = app
        .example_save(example_draft(
            &second_request,
            "Second example",
            snapshot("http://127.0.0.1:8787/second"),
            None,
        ))
        .await
        .unwrap();
    let first_example_path =
        examples_dir(&root, &first_request).join(format!("{}.yaml", first_example.id));
    let second_example_path =
        examples_dir(&root, &second_request).join(format!("{}.yaml", second_example.id));
    assert!(first_example_path.exists());
    assert!(second_example_path.exists());

    app.delete_request(&first_request).await.unwrap();
    assert!(!request_file(&root, &first_request).exists());
    assert!(!examples_dir(&root, &first_request).exists());
    assert!(!root
        .join("collections/col-default/requests")
        .join(&first_request)
        .exists());
    // Other request + its example are untouched.
    assert!(request_file(&root, &second_request).exists());
    assert!(second_example_path.exists());
    let remaining = app.example_list(&second_request).await.unwrap();
    assert_eq!(remaining.examples.len(), 1);
    assert_eq!(remaining.examples[0].id, second_example.id);
}

#[tokio::test]
async fn delete_request_recovery_handles_request_and_example_directory_failures() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let view = app.workspace_open().await.unwrap();
    let request_id = first_request_id(&view);
    let saved = app
        .example_save(example_draft(
            &request_id,
            "Example",
            snapshot("http://127.0.0.1:8787/ok"),
            None,
        ))
        .await
        .unwrap();
    let example_path = examples_dir(&root, &request_id).join(format!("{}.yaml", saved.id));
    assert!(example_path.exists());

    // Case 1: synchronous delete_request deletes the request YAML, then fails while removing
    // the example directory. The journal must be kept and the next open must retry idempotently.
    let blocker = block_deletion(&example_path);
    let error = app.delete_request(&request_id).await.unwrap_err();
    assert_eq!(error.code, error_codes::STORAGE_ERROR);
    assert!(
        journal_path(&root).exists(),
        "journal must be kept for retry"
    );
    assert!(example_path.exists());
    assert!(!request_file(&root, &request_id).exists());
    drop(blocker);
    let recovered = app.workspace_open().await.unwrap();
    assert!(recovered
        .requests
        .iter()
        .all(|item| item.id.0 != request_id));
    assert!(!examples_dir(&root, &request_id).exists());
    assert!(!journal_path(&root).exists());

    // Case 2: the example directory was already removed but deleting the request YAML failed.
    let second_request = app
        .request_save(draft("GET", "http://127.0.0.1:8787/two"))
        .await
        .unwrap()
        .id
        .0;
    let second_example = app
        .example_save(example_draft(
            &second_request,
            "Example two",
            snapshot("http://127.0.0.1:8787/two"),
            None,
        ))
        .await
        .unwrap();
    let second_example_dir = examples_dir(&root, &second_request);
    assert!(second_example_dir
        .join(format!("{}.yaml", second_example.id))
        .exists());
    remove_request_reference(&root, &second_request);
    write_delete_request_journal(&root, &second_request);
    fs::remove_dir_all(&second_example_dir).unwrap();
    let blocker = block_deletion(&request_file(&root, &second_request));
    let error = app.workspace_open().await.unwrap_err();
    assert_eq!(error.code, error_codes::STORAGE_ERROR);
    assert!(journal_path(&root).exists());
    assert!(request_file(&root, &second_request).exists());
    drop(blocker);
    app.workspace_open().await.unwrap();
    assert!(!request_file(&root, &second_request).exists());
    assert!(!second_example_dir.exists());
    assert!(!journal_path(&root).exists());
}

#[tokio::test]
async fn create_request_rollback_only_cleans_the_new_request_and_keeps_other_examples() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let view = app.workspace_open().await.unwrap();
    let existing_request = first_request_id(&view);
    let existing_example = app
        .example_save(example_draft(
            &existing_request,
            "Existing",
            snapshot("http://127.0.0.1:8787/existing"),
            None,
        ))
        .await
        .unwrap();
    let existing_example_path =
        examples_dir(&root, &existing_request).join(format!("{}.yaml", existing_example.id));

    // Simulate a crashed createRequest that never reached the collection commit point.
    let new_request = "req-0000000000000000000000000000000b";
    let new_dir = root
        .join("collections/col-default/requests")
        .join(new_request);
    fs::create_dir_all(new_dir.join("examples")).unwrap();
    fs::write(new_dir.join("examples/leftover.txt"), "unused").unwrap();
    fs::write(
        request_file(&root, new_request),
        "formatVersion: 1\nid: not-valid\n",
    )
    .unwrap();
    fs::write(
        journal_path(&root),
        format!(
            "{{\"version\":1,\"kind\":\"createRequest\",\"requestId\":\"{new_request}\",\"collectionId\":\"col-default\"}}"
        ),
    )
    .unwrap();
    app.workspace_open().await.unwrap();
    assert!(!request_file(&root, new_request).exists());
    assert!(!new_dir.exists());
    assert!(!journal_path(&root).exists());
    assert!(existing_example_path.exists());
    let list = app.example_list(&existing_request).await.unwrap();
    assert_eq!(list.examples.len(), 1);
    assert_eq!(list.examples[0].id, existing_example.id);
}

#[tokio::test]
async fn empty_collection_can_be_deleted_after_request_cascade() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let view = app.workspace_open().await.unwrap();
    let request_id = first_request_id(&view);
    app.collection_create("Second".into()).await.unwrap();
    app.example_save(example_draft(
        &request_id,
        "Example",
        snapshot("http://127.0.0.1:8787/ok"),
        None,
    ))
    .await
    .unwrap();
    app.delete_request(&request_id).await.unwrap();
    let after = app.collection_delete("col-default").await.unwrap();
    assert!(after
        .collections
        .iter()
        .all(|collection| collection.id != "col-default"));
    assert!(!root.join("collections").join("col-default").exists());
}

async fn set_active_env_variables(app: &Application, variables: Vec<EnvironmentVariable>) {
    let list = app.environment_list().await.unwrap();
    let active_id = list.active_environment_id.clone().unwrap();
    let active = list
        .environments
        .iter()
        .find(|environment| environment.id == active_id)
        .unwrap();
    app.environment_update(EnvironmentDraft {
        id: EnvironmentId(active_id.0.clone()),
        name: active.name.clone(),
        variables,
        base_revision: Some(active.revision.clone()),
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn templated_examples_save_list_load_and_survive_restart() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let view = app.workspace_open().await.unwrap();
    let request_id = first_request_id(&view);
    let created = app.environment_create("Templates".into()).await.unwrap();
    let active_id = created.active_environment_id.clone().unwrap();
    let active = created
        .environments
        .iter()
        .find(|environment| environment.id == active_id)
        .unwrap();
    app.environment_update(EnvironmentDraft {
        id: EnvironmentId(active_id.0.clone()),
        name: active.name.clone(),
        variables: vec![
            EnvironmentVariable::plain("payload", "{\"user\":\"demo\"}", true),
            EnvironmentVariable::plain("hname", "X-Trace", true),
            EnvironmentVariable::plain("token", "Bearer abc", true),
            EnvironmentVariable::plain("base", "http://127.0.0.1:8787", true),
        ],
        base_revision: Some(active.revision.clone()),
    })
    .await
    .unwrap();

    let mut templated = snapshot("{{base}}/ok");
    templated.method = "POST".into();
    templated.query = vec![];
    templated.headers = vec![
        KeyValue::enabled("{{hname}}", "{{token}}"),
        KeyValue::enabled("Accept", "application/json"),
    ];
    templated.body_kind = BodyKind::Json;
    templated.body = "{{payload}}".into();
    templated.timeout_ms = 5_000;
    templated.auth_ref = None;

    let saved = app
        .example_save(example_draft(
            &request_id,
            "Templated example",
            templated.clone(),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(saved.request.url, "{{base}}/ok");
    assert_eq!(saved.request.headers[0].key, "{{hname}}");
    assert_eq!(saved.request.headers[0].value, "{{token}}");
    assert_eq!(saved.request.body, "{{payload}}");
    let stored_path = examples_dir(&root, &request_id).join(format!("{}.yaml", saved.id));
    let stored = fs::read_to_string(&stored_path).unwrap();
    assert!(stored.contains("{{base}}/ok"));
    assert!(stored.contains("{{hname}}"));
    assert!(stored.contains("{{token}}"));
    assert!(stored.contains("{{payload}}"));
    assert!(!stored.contains("127.0.0.1"));
    assert!(!stored.contains("X-Trace"));
    assert!(!stored.contains("Bearer abc"));
    assert!(!stored.contains("demo"));

    let list = app.example_list(&request_id).await.unwrap();
    assert_eq!(list.examples.len(), 1);
    assert_eq!(list.examples[0].id, saved.id);
    let loaded = app.example_load(&request_id, &saved.id).await.unwrap();
    assert_eq!(loaded.request, templated);

    // Restart: repository read path still accepts the unresolved template.
    let reopened = app_at(&root).await;
    let reopened_list = reopened.example_list(&request_id).await.unwrap();
    assert_eq!(reopened_list.examples.len(), 1);
    let reopened_loaded = reopened.example_load(&request_id, &saved.id).await.unwrap();
    assert_eq!(reopened_loaded.request, templated);

    // Missing variable references still fail in Application resolution.
    let mut missing = templated.clone();
    missing.body = "{{missing}}".into();
    let error = app
        .example_save(example_draft(&request_id, "Missing var", missing, None))
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::VARIABLE_UNRESOLVED);

    // A variable resolving to invalid JSON is rejected after resolution.
    set_active_env_variables(
        &app,
        vec![
            EnvironmentVariable::plain("payload", "not-json", true),
            EnvironmentVariable::plain("hname", "X-Trace", true),
            EnvironmentVariable::plain("token", "Bearer abc", true),
            EnvironmentVariable::plain("base", "http://127.0.0.1:8787", true),
        ],
    )
    .await;
    let error = app
        .example_save(example_draft(
            &request_id,
            "Resolved bad json",
            templated.clone(),
            None,
        ))
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert!(error.field_errors.iter().any(|issue| issue.field == "body"));

    // A literal template-free invalid JSON body remains rejected.
    set_active_env_variables(
        &app,
        vec![
            EnvironmentVariable::plain("payload", "{\"user\":\"demo\"}", true),
            EnvironmentVariable::plain("hname", "X-Trace", true),
            EnvironmentVariable::plain("token", "Bearer abc", true),
            EnvironmentVariable::plain("base", "http://127.0.0.1:8787", true),
        ],
    )
    .await;
    let mut invalid_literal = templated.clone();
    invalid_literal.body = "{not-json".into();
    let error = app
        .example_save(example_draft(
            &request_id,
            "Literal bad json",
            invalid_literal,
            None,
        ))
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert!(error.field_errors.iter().any(|issue| issue.field == "body"));
}

#[tokio::test]
async fn example_response_headers_are_validated_before_redaction() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let view = app.workspace_open().await.unwrap();
    let request_id = first_request_id(&view);
    let response = |headers: Vec<SavedResponseHeader>| SavedExampleResponse {
        status: 200,
        headers,
        body: "ok".into(),
        body_truncated: false,
        body_invalid_utf8: false,
        body_bytes: 2,
        duration_ms: Some(1),
    };
    let header = |key: &str, value: &str| SavedResponseHeader {
        key: key.into(),
        value: value.into(),
    };

    let invalid_cases = vec![
        (vec![header("Bad Header", "ok")], "response.headers[0].key"),
        (
            vec![header("Set-Cookie", "a\r\nX-Injected: 1")],
            "response.headers[0].value",
        ),
        (vec![header("X-Nul", "a\0b")], "response.headers[0].value"),
        (
            vec![header("X-H", "v"); limits::MAX_HEADERS + 1],
            "response.headers",
        ),
        (
            vec![header(
                "X-Big",
                &"a".repeat(limits::MAX_RESPONSE_HEADER_BYTES),
            )],
            "response.headers",
        ),
    ];
    for (headers, field) in invalid_cases {
        let error = app
            .example_save(example_draft(
                &request_id,
                "Bad response headers",
                snapshot("http://127.0.0.1:8787/ok"),
                Some(response(headers)),
            ))
            .await
            .unwrap_err();
        assert_eq!(error.code, error_codes::INVALID_INPUT);
        assert!(
            error.field_errors.iter().any(|issue| issue.field == field),
            "missing field {field}: {:?}",
            error.field_errors
        );
    }
    assert!(app
        .example_list(&request_id)
        .await
        .unwrap()
        .examples
        .is_empty());

    // Exactly MAX_HEADERS valid headers are accepted and sensitive values redact afterwards.
    let mut headers = vec![header("Set-Cookie", "session=secret")];
    headers.push(header("X-Trace", "keep"));
    for index in 0..limits::MAX_HEADERS - 2 {
        headers.push(header(&format!("X-H{index}"), "v"));
    }
    let saved = app
        .example_save(example_draft(
            &request_id,
            "Max headers",
            snapshot("http://127.0.0.1:8787/ok"),
            Some(response(headers)),
        ))
        .await
        .unwrap();
    let saved_response = saved.response.unwrap();
    assert_eq!(saved_response.headers.len(), limits::MAX_HEADERS);
    assert_eq!(saved_response.headers[0].value, "[REDACTED]");
    assert_eq!(saved_response.headers[1].value, "keep");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn example_list_tolerates_concurrent_example_deletes() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let view = app.workspace_open().await.unwrap();
    let request_id = first_request_id(&view);
    let mut ids = Vec::new();
    for index in 0..24 {
        let saved = app
            .example_save(example_draft(
                &request_id,
                &format!("Example {index}"),
                snapshot("http://127.0.0.1:8787/ok"),
                None,
            ))
            .await
            .unwrap();
        ids.push(saved.id);
    }
    let delete_ids = ids[..12].to_vec();
    let lister = app.clone();
    let list_request = request_id.clone();
    let list_task = tokio::spawn(async move {
        let mut results = Vec::new();
        for _ in 0..40 {
            results.push(lister.example_list(&list_request).await);
        }
        results
    });
    let deleter = app.clone();
    let delete_request = request_id.clone();
    let delete_task = tokio::spawn(async move {
        for id in delete_ids {
            deleter.example_delete(&delete_request, &id).await.unwrap();
        }
    });
    let (list_results, delete_result) = tokio::join!(list_task, delete_task);
    delete_result.unwrap();
    for result in list_results.unwrap() {
        let list = result.expect("list must tolerate names removed after directory enumeration");
        assert_eq!(list.request_id, request_id);
    }
    let final_list = app.example_list(&request_id).await.unwrap();
    assert_eq!(final_list.examples.len(), 12);
    assert!(final_list
        .examples
        .iter()
        .all(|summary| ids[12..].contains(&summary.id)));
}
