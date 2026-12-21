//! Git-friendly YAML workspace storage. YAML files are the single source of truth for
//! collections and requests; writes are atomic and guarded by optimistic revisions.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use apix_core::domain::limits::WORKSPACE_FORMAT_VERSION;
use apix_core::domain::{
    error_codes, is_safe_local_id, AppError, BodyKind, Collection, KeyValue, RequestDefinition,
    RequestDraft, RequestHooks, RequestId, WorkspaceView,
};
use apix_core::ports::{IdGenerator, WorkspaceRepository};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const DEFAULT_COLLECTION_ID: &str = "col-default";

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceFile {
    format_version: u32,
    id: String,
    name: String,
    collections: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CollectionFile {
    format_version: u32,
    id: String,
    name: String,
    request_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KeyValueFile {
    key: String,
    value: String,
    enabled: bool,
}

impl From<&KeyValue> for KeyValueFile {
    fn from(value: &KeyValue) -> Self {
        Self {
            key: value.key.clone(),
            value: value.value.clone(),
            enabled: value.enabled,
        }
    }
}

impl From<KeyValueFile> for KeyValue {
    fn from(value: KeyValueFile) -> Self {
        Self {
            key: value.key,
            value: value.value,
            enabled: value.enabled,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum BodyKindFile {
    None,
    Json,
    Raw,
}

impl From<BodyKind> for BodyKindFile {
    fn from(value: BodyKind) -> Self {
        match value {
            BodyKind::None => Self::None,
            BodyKind::Json => Self::Json,
            BodyKind::Raw => Self::Raw,
        }
    }
}

impl From<BodyKindFile> for BodyKind {
    fn from(value: BodyKindFile) -> Self {
        match value {
            BodyKindFile::None => Self::None,
            BodyKindFile::Json => Self::Json,
            BodyKindFile::Raw => Self::Raw,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RequestFile {
    format_version: u32,
    id: String,
    revision: String,
    method: String,
    url: String,
    query: Vec<KeyValueFile>,
    headers: Vec<KeyValueFile>,
    body_kind: BodyKindFile,
    body: String,
    pre_request_script: Option<String>,
    post_response_script: Option<String>,
    timeout_ms: u64,
}

impl RequestFile {
    fn into_definition(self) -> Result<RequestDefinition, AppError> {
        if self.format_version != WORKSPACE_FORMAT_VERSION {
            return Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "Request file formatVersion is not supported",
                false,
            ));
        }
        if !is_safe_local_id(&self.id) || !self.id.starts_with("req-") {
            return Err(AppError::storage("Stored request has an invalid id"));
        }
        if self.revision.is_empty() {
            return Err(AppError::storage("Stored request has an empty revision"));
        }
        Ok(RequestDefinition {
            id: RequestId(self.id),
            revision: self.revision,
            method: self.method,
            url: self.url,
            query: self.query.into_iter().map(Into::into).collect(),
            headers: self.headers.into_iter().map(Into::into).collect(),
            body_kind: self.body_kind.into(),
            body: self.body,
            hooks: RequestHooks {
                pre_request: self.pre_request_script,
                post_response: self.post_response_script,
            },
            timeout_ms: self.timeout_ms,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn from_parts(
        id: String,
        revision: String,
        method: String,
        url: String,
        query: &[KeyValue],
        headers: &[KeyValue],
        body_kind: BodyKind,
        body: String,
        hooks: RequestHooks,
        timeout_ms: u64,
    ) -> Self {
        Self {
            format_version: WORKSPACE_FORMAT_VERSION,
            id,
            revision,
            method,
            url,
            query: query.iter().map(Into::into).collect(),
            headers: headers.iter().map(Into::into).collect(),
            body_kind: body_kind.into(),
            body,
            pre_request_script: hooks.pre_request,
            post_response_script: hooks.post_response,
            timeout_ms,
        }
    }
}

pub struct FileWorkspaceRepository {
    root: PathBuf,
    ids: Arc<dyn IdGenerator>,
    write_lock: Mutex<()>,
}

impl FileWorkspaceRepository {
    pub fn new(root: PathBuf, ids: Arc<dyn IdGenerator>) -> Self {
        Self {
            root,
            ids,
            write_lock: Mutex::new(()),
        }
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, ()>, AppError> {
        self.write_lock
            .lock()
            .map_err(|_| AppError::storage("Workspace lock is unavailable"))
    }

    fn workspace_path(&self) -> PathBuf {
        self.root.join("apix.yaml")
    }

    fn collection_dir(&self, collection_id: &str) -> PathBuf {
        self.root.join("collections").join(collection_id)
    }

    fn collection_path(&self, collection_id: &str) -> PathBuf {
        self.collection_dir(collection_id).join("collection.yaml")
    }

    fn request_path(&self, collection_id: &str, request_id: &str) -> PathBuf {
        self.collection_dir(collection_id)
            .join("requests")
            .join(format!("{request_id}.yaml"))
    }

    fn ensure_initialized(&self) -> Result<(), AppError> {
        let workspace_path = self.workspace_path();
        if workspace_path.exists() {
            return Ok(());
        }
        fs::create_dir_all(&self.root)
            .map_err(|_| AppError::storage("Failed to create workspace directory"))?;

        let request_id = self.ids.next_id("req");
        let revision = self.ids.next_id("rev");
        let seed_request = RequestFile::from_parts(
            request_id.clone(),
            revision,
            "GET".to_owned(),
            "http://127.0.0.1:8787/ok".to_owned(),
            &[],
            &[KeyValue::enabled("Accept", "application/json")],
            BodyKind::None,
            String::new(),
            RequestHooks::default(),
            30_000,
        );
        let collection = CollectionFile {
            format_version: WORKSPACE_FORMAT_VERSION,
            id: DEFAULT_COLLECTION_ID.to_owned(),
            name: "Default".to_owned(),
            request_ids: vec![request_id.clone()],
        };
        let workspace = WorkspaceFile {
            format_version: WORKSPACE_FORMAT_VERSION,
            id: self.ids.next_id("ws"),
            name: "Local Workspace".to_owned(),
            collections: vec![DEFAULT_COLLECTION_ID.to_owned()],
        };

        fs::create_dir_all(self.collection_dir(DEFAULT_COLLECTION_ID).join("requests"))
            .map_err(|_| AppError::storage("Failed to create collection directory"))?;
        write_yaml_atomic(
            &self.request_path(DEFAULT_COLLECTION_ID, &request_id),
            &seed_request,
        )?;
        write_yaml_atomic(&self.collection_path(DEFAULT_COLLECTION_ID), &collection)?;
        write_yaml_atomic(&workspace_path, &workspace)?;
        Ok(())
    }

    fn read_workspace_file(&self) -> Result<WorkspaceFile, AppError> {
        let raw = fs::read_to_string(self.workspace_path())
            .map_err(|_| AppError::storage("Failed to read workspace file"))?;
        let workspace: WorkspaceFile = serde_yaml_ng::from_str(&raw)
            .map_err(|_| AppError::storage("Workspace file is not valid YAML"))?;
        if workspace.format_version != WORKSPACE_FORMAT_VERSION {
            return Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "Workspace formatVersion is not supported",
                false,
            ));
        }
        Ok(workspace)
    }

    fn read_collection_file(&self, collection_id: &str) -> Result<CollectionFile, AppError> {
        if !is_safe_local_id(collection_id) {
            return Err(AppError::storage("Workspace collection id is invalid"));
        }
        let raw = fs::read_to_string(self.collection_path(collection_id))
            .map_err(|_| AppError::storage("Failed to read collection file"))?;
        let collection: CollectionFile = serde_yaml_ng::from_str(&raw)
            .map_err(|_| AppError::storage("Collection file is not valid YAML"))?;
        if collection.format_version != WORKSPACE_FORMAT_VERSION {
            return Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "Collection formatVersion is not supported",
                false,
            ));
        }
        if collection.id != collection_id {
            return Err(AppError::storage(
                "Collection file id does not match its layout",
            ));
        }
        Ok(collection)
    }

    fn read_request_file(
        &self,
        collection_id: &str,
        request_id: &str,
    ) -> Result<RequestDefinition, AppError> {
        if !is_safe_local_id(request_id) || !request_id.starts_with("req-") {
            return Err(AppError::validation(
                "Invalid request id",
                vec![apix_core::domain::FieldIssue::new(
                    "requestId",
                    "Invalid request identifier",
                )],
            ));
        }
        let path = self.request_path(collection_id, request_id);
        let raw = match fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(AppError::new(
                    error_codes::REQUEST_NOT_FOUND,
                    "Request was not found",
                    false,
                ));
            }
            Err(_) => return Err(AppError::storage("Failed to read request file")),
        };
        let file: RequestFile = serde_yaml_ng::from_str(&raw)
            .map_err(|_| AppError::storage("Request file is not valid YAML"))?;
        if file.id != request_id {
            return Err(AppError::storage(
                "Request file id does not match its filename",
            ));
        }
        file.into_definition()
    }

    fn locate_request(&self, request_id: &str) -> Result<(String, RequestDefinition), AppError> {
        if !is_safe_local_id(request_id) || !request_id.starts_with("req-") {
            return Err(AppError::validation(
                "Invalid request id",
                vec![apix_core::domain::FieldIssue::new(
                    "requestId",
                    "Invalid request identifier",
                )],
            ));
        }
        let workspace = self.read_workspace_file()?;
        for collection_id in workspace.collections {
            let collection = self.read_collection_file(&collection_id)?;
            if collection.request_ids.iter().any(|id| id == request_id) {
                let definition = self.read_request_file(&collection_id, request_id)?;
                return Ok((collection_id, definition));
            }
        }
        Err(AppError::new(
            error_codes::REQUEST_NOT_FOUND,
            "Request was not found",
            false,
        ))
    }
}

#[async_trait]
impl WorkspaceRepository for FileWorkspaceRepository {
    async fn open(&self) -> Result<WorkspaceView, AppError> {
        let _guard = self.lock()?;
        self.ensure_initialized()?;
        let workspace = self.read_workspace_file()?;
        let mut collections = Vec::new();
        let mut requests = Vec::new();
        for collection_id in &workspace.collections {
            let collection = self.read_collection_file(collection_id)?;
            for request_id in &collection.request_ids {
                let definition = self.read_request_file(collection_id, request_id)?;
                requests.push(definition.summary());
            }
            collections.push(Collection {
                id: collection.id,
                name: collection.name,
                request_ids: collection.request_ids,
            });
        }
        Ok(WorkspaceView {
            workspace_id: workspace.id,
            workspace_name: workspace.name,
            format_version: workspace.format_version,
            collections,
            requests,
        })
    }

    async fn load_request(&self, id: &RequestId) -> Result<RequestDefinition, AppError> {
        let _guard = self.lock()?;
        let (_, definition) = self.locate_request(id.as_str())?;
        Ok(definition)
    }

    async fn save_request(&self, draft: RequestDraft) -> Result<RequestDefinition, AppError> {
        let _guard = self.lock()?;
        self.ensure_initialized()?;

        match &draft.id {
            Some(id) => {
                let request_id = id.as_str().to_owned();
                let (collection_id, existing) = self.locate_request(&request_id)?;
                let expected = draft.base_revision.as_deref();
                if expected != Some(existing.revision.as_str()) {
                    return Err(AppError::conflict(&existing.revision));
                }
                let revision = self.ids.next_id("rev");
                let file = RequestFile::from_parts(
                    request_id.clone(),
                    revision.clone(),
                    draft.method,
                    draft.url,
                    &draft.query,
                    &draft.headers,
                    draft.body_kind,
                    draft.body,
                    draft.hooks,
                    draft.timeout_ms,
                );
                write_yaml_atomic(&self.request_path(&collection_id, &request_id), &file)?;
                Ok(RequestDefinition {
                    id: RequestId(request_id),
                    revision,
                    method: file.method,
                    url: file.url,
                    query: file.query.into_iter().map(Into::into).collect(),
                    headers: file.headers.into_iter().map(Into::into).collect(),
                    body_kind: file.body_kind.into(),
                    body: file.body,
                    hooks: RequestHooks {
                        pre_request: file.pre_request_script,
                        post_response: file.post_response_script,
                    },
                    timeout_ms: file.timeout_ms,
                })
            }
            None => {
                let workspace = self.read_workspace_file()?;
                let collection_id = workspace
                    .collections
                    .first()
                    .cloned()
                    .unwrap_or_else(|| DEFAULT_COLLECTION_ID.to_owned());
                let request_id = self.ids.next_id("req");
                let revision = self.ids.next_id("rev");
                let file = RequestFile::from_parts(
                    request_id.clone(),
                    revision.clone(),
                    draft.method,
                    draft.url,
                    &draft.query,
                    &draft.headers,
                    draft.body_kind,
                    draft.body,
                    draft.hooks,
                    draft.timeout_ms,
                );
                let mut collection = self.read_collection_file(&collection_id)?;
                fs::create_dir_all(self.collection_dir(&collection_id).join("requests"))
                    .map_err(|_| AppError::storage("Failed to create request directory"))?;
                write_yaml_atomic(&self.request_path(&collection_id, &request_id), &file)?;
                collection.request_ids.push(request_id.clone());
                write_yaml_atomic(&self.collection_path(&collection_id), &collection)?;
                Ok(RequestDefinition {
                    id: RequestId(request_id),
                    revision,
                    method: file.method,
                    url: file.url,
                    query: file.query.into_iter().map(Into::into).collect(),
                    headers: file.headers.into_iter().map(Into::into).collect(),
                    body_kind: file.body_kind.into(),
                    body: file.body,
                    hooks: RequestHooks {
                        pre_request: file.pre_request_script,
                        post_response: file.post_response_script,
                    },
                    timeout_ms: file.timeout_ms,
                })
            }
        }
    }
}

fn write_yaml_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), AppError> {
    let yaml = serde_yaml_ng::to_string(value)
        .map_err(|_| AppError::storage("Failed to serialize YAML"))?;
    atomic_write(path, yaml.as_bytes())
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), AppError> {
    let parent = path
        .parent()
        .ok_or_else(|| AppError::storage("Target file has no parent directory"))?;
    fs::create_dir_all(parent)
        .map_err(|_| AppError::storage("Failed to create storage directory"))?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| AppError::storage("Target file name is invalid"))?;
    let temp_path = parent.join(format!(".{file_name}.{}.tmp", Uuid::new_v4().simple()));
    let result = (|| -> std::io::Result<()> {
        let mut file = fs::File::create(&temp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp_path, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp_path);
        return Err(AppError::storage(
            "Failed to write workspace file atomically",
        ));
    }
    #[cfg(unix)]
    {
        if let Ok(dir) = fs::File::open(parent) {
            let _ = dir.sync_all();
        }
    }
    Ok(())
}

/// A small helper used by tests to inspect the single-file layout: returns all request YAML paths.
#[cfg(test)]
fn request_files(root: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let requests_dir = root
        .join("collections")
        .join(DEFAULT_COLLECTION_ID)
        .join("requests");
    if let Ok(entries) = fs::read_dir(requests_dir) {
        for entry in entries.flatten() {
            if entry.path().extension().and_then(|e| e.to_str()) == Some("yaml") {
                paths.push(entry.path());
            }
        }
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tempfile::TempDir;

    use crate::ids::UuidGenerator;

    fn repository(root: &Path) -> FileWorkspaceRepository {
        FileWorkspaceRepository::new(root.to_path_buf(), Arc::new(UuidGenerator))
    }

    fn sample_draft(method: &str, url: &str) -> RequestDraft {
        RequestDraft {
            id: None,
            method: method.to_owned(),
            url: url.to_owned(),
            query: vec![
                KeyValue::enabled("q", "a b"),
                KeyValue {
                    key: "q".into(),
                    value: "disabled".into(),
                    enabled: false,
                },
            ],
            headers: vec![
                KeyValue::enabled("X-Dup", "1"),
                KeyValue::enabled("X-Dup", "2"),
                KeyValue {
                    key: "X-Off".into(),
                    value: "no".into(),
                    enabled: false,
                },
            ],
            body_kind: BodyKind::Json,
            body: "{\n  \"b\": 2,\n  \"a\": 1\n}".into(),
            hooks: RequestHooks {
                pre_request: Some("console.log('pre does not run')".into()),
                post_response: Some("console.log('post does not run')".into()),
            },
            timeout_ms: 12_345,
            base_revision: None,
        }
    }

    #[tokio::test]
    async fn creates_workspace_with_collection_and_request_and_reopens_identically() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        let view = repo.open().await.unwrap();
        assert_eq!(view.format_version, WORKSPACE_FORMAT_VERSION);
        assert_eq!(view.collections.len(), 1);
        assert_eq!(view.requests.len(), 1);
        let workspace_yaml = fs::read_to_string(temp.path().join("apix.yaml")).unwrap();
        assert!(workspace_yaml.contains("formatVersion: 1"));
        assert!(workspace_yaml.contains("col-default"));
        let request_path = request_files(temp.path());
        assert_eq!(request_path.len(), 1);
        let request_yaml = fs::read_to_string(&request_path[0]).unwrap();
        assert!(request_yaml.contains("formatVersion: 1"));
        assert!(request_yaml.contains("id: req-"));

        let reopened = repository(temp.path());
        let view2 = reopened.open().await.unwrap();
        assert_eq!(view2, view);
        let summary = &view.requests[0];
        let loaded = reopened
            .load_request(&RequestId(summary.id.0.clone()))
            .await
            .unwrap();
        assert_eq!(loaded.method, "GET");
        assert_eq!(loaded.revision, summary.revision);
    }

    #[tokio::test]
    async fn yaml_roundtrip_preserves_duplicates_disabled_rows_order_body_and_hooks() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let draft = sample_draft("POST", "http://127.0.0.1:8787/echo");
        let saved = repo.save_request(draft.clone()).await.unwrap();
        assert!(saved.id.0.starts_with("req-"));
        assert_eq!(saved.headers.len(), 3);
        assert_eq!(saved.headers[1].value, "2");
        assert!(!saved.headers[2].enabled);
        assert!(!saved.query[1].enabled);
        assert_eq!(saved.body, "{\n  \"b\": 2,\n  \"a\": 1\n}");
        assert_eq!(
            saved.hooks.pre_request.as_deref(),
            Some("console.log('pre does not run')")
        );
        assert_eq!(saved.timeout_ms, 12_345);

        let reopened = repository(temp.path());
        let loaded = reopened.load_request(&saved.id).await.unwrap();
        assert_eq!(loaded, saved);
        let yaml = fs::read_to_string(
            temp.path()
                .join("collections")
                .join(DEFAULT_COLLECTION_ID)
                .join("requests")
                .join(format!("{}.yaml", saved.id.0)),
        )
        .unwrap();
        assert!(yaml.contains("formatVersion: 1"));
        assert!(yaml.contains("bodyKind: json"));
        assert!(yaml.contains("enabled: false"));
        assert!(yaml.contains("timeoutMs: 12345"));
        assert!(yaml.contains("preRequestScript:"));
    }

    #[tokio::test]
    async fn stale_base_revision_is_rejected_without_overwriting_file() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let created = repo
            .save_request(sample_draft("GET", "http://127.0.0.1:8787/ok"))
            .await
            .unwrap();
        let path = temp
            .path()
            .join("collections")
            .join(DEFAULT_COLLECTION_ID)
            .join("requests")
            .join(format!("{}.yaml", created.id.0));
        let before = fs::read(&path).unwrap();

        let mut first_edit = sample_draft("GET", "http://127.0.0.1:8787/ok");
        first_edit.id = Some(created.id.clone());
        first_edit.base_revision = Some(created.revision.clone());
        first_edit.url = "http://127.0.0.1:8787/ok?from=first".into();
        let updated = repo.save_request(first_edit).await.unwrap();
        assert_ne!(updated.revision, created.revision);
        let after_first = fs::read(&path).unwrap();
        assert_ne!(before, after_first);

        let mut stale_edit = sample_draft("GET", "http://127.0.0.1:8787/ok");
        stale_edit.id = Some(created.id.clone());
        stale_edit.base_revision = Some(created.revision.clone());
        stale_edit.url = "http://127.0.0.1:8787/ok?from=stale".into();
        let conflict = repo.save_request(stale_edit).await.unwrap_err();
        assert_eq!(conflict.code, error_codes::SAVE_CONFLICT);
        assert_eq!(
            conflict.details.get("currentRevision"),
            Some(&updated.revision)
        );
        assert_eq!(
            fs::read(&path).unwrap(),
            after_first,
            "original file must not change"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn concurrent_saves_with_same_base_revision_allow_exactly_one_winner() {
        let temp = TempDir::new().unwrap();
        let repo = Arc::new(repository(temp.path()));
        repo.open().await.unwrap();
        let created = repo
            .save_request(sample_draft("GET", "http://127.0.0.1:8787/ok"))
            .await
            .unwrap();

        let mut left = sample_draft("GET", "http://127.0.0.1:8787/left");
        left.id = Some(created.id.clone());
        left.base_revision = Some(created.revision.clone());
        let mut right = sample_draft("GET", "http://127.0.0.1:8787/right");
        right.id = Some(created.id.clone());
        right.base_revision = Some(created.revision.clone());
        let repo_left = Arc::clone(&repo);
        let repo_right = Arc::clone(&repo);
        let (left_result, right_result) = tokio::join!(
            async move { repo_left.save_request(left).await },
            async move { repo_right.save_request(right).await }
        );
        let successes = [&left_result, &right_result]
            .iter()
            .filter(|result| result.is_ok())
            .count();
        let conflicts = [&left_result, &right_result]
            .iter()
            .filter(
                |result| matches!(result, Err(error) if error.code == error_codes::SAVE_CONFLICT),
            )
            .count();
        assert_eq!(successes, 1);
        assert_eq!(conflicts, 1);
        let no_temp_files = fs::read_dir(
            temp.path()
                .join("collections")
                .join(DEFAULT_COLLECTION_ID)
                .join("requests"),
        )
        .unwrap()
        .flatten()
        .all(|entry| !entry.file_name().to_string_lossy().ends_with(".tmp"));
        assert!(no_temp_files);
    }

    #[tokio::test]
    async fn unsupported_format_version_and_missing_request_fail_clearly() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let path = request_files(temp.path())[0].clone();
        let yaml = fs::read_to_string(&path).unwrap();
        let bad = yaml.replace("formatVersion: 1", "formatVersion: 99");
        fs::write(&path, bad).unwrap();
        let error = repo
            .load_request(&RequestId(
                yaml.lines()
                    .find_map(|line| line.strip_prefix("id: "))
                    .unwrap()
                    .to_owned(),
            ))
            .await
            .unwrap_err();
        assert_eq!(error.code, error_codes::UNSUPPORTED_FORMAT);

        let missing = repo
            .load_request(&RequestId("req-does-not-exist".into()))
            .await
            .unwrap_err();
        assert_eq!(missing.code, error_codes::REQUEST_NOT_FOUND);
    }

    #[tokio::test]
    async fn save_rejects_missing_base_revision_and_path_traversal_ids() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let created = repo
            .save_request(sample_draft("GET", "http://127.0.0.1:8787/ok"))
            .await
            .unwrap();
        let mut missing_base = sample_draft("GET", "http://127.0.0.1:8787/ok");
        missing_base.id = Some(created.id.clone());
        missing_base.base_revision = None;
        let error = repo.save_request(missing_base).await.unwrap_err();
        assert_eq!(error.code, error_codes::SAVE_CONFLICT);
        let traversal = repo
            .load_request(&RequestId("../../apix".into()))
            .await
            .unwrap_err();
        assert_eq!(traversal.code, error_codes::INVALID_INPUT);
    }
}
