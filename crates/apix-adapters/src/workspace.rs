//! Git-friendly YAML workspace storage. YAML files are the single source of truth for
//! collections and requests; writes are atomic and guarded by optimistic revisions.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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
/// Production default wait for the cross-process workspace OS lock.
pub const DEFAULT_LOCK_TIMEOUT: Duration = Duration::from_secs(2);
const LOCK_POLL_INTERVAL: Duration = Duration::from_millis(10);
/// Recovery record (transaction intent journal) stored under `.apix/`.
pub const RECOVERY_RECORD_FILE: &str = "pending-tx.json";
const RECOVERY_VERSION: u32 = 1;
const TX_CREATE_REQUEST: &str = "createRequest";
const TX_INIT_WORKSPACE: &str = "initWorkspace";

/// A recovery record is written atomically before a multi-file mutation starts. Its presence
/// tells the next `open`/`save` how to deterministically finish or roll back the mutation.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PendingTransaction {
    version: u32,
    kind: String,
    request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    collection_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    workspace_id: Option<String>,
}

enum PendingTx {
    CreateRequest {
        collection_id: String,
        request_id: String,
    },
    InitWorkspace {
        request_id: String,
        workspace_id: String,
    },
}

fn invalid_recovery_record() -> AppError {
    // Explicit failure rule: a corrupt/untrusted recovery record never triggers speculative
    // repair or silent overwrites; workspace YAML stays untouched until an operator inspects it.
    AppError::storage("Workspace recovery record is invalid")
}

impl PendingTransaction {
    fn create_request(collection_id: &str, request_id: &str) -> Self {
        Self {
            version: RECOVERY_VERSION,
            kind: TX_CREATE_REQUEST.to_owned(),
            request_id: request_id.to_owned(),
            collection_id: Some(collection_id.to_owned()),
            workspace_id: None,
        }
    }

    fn init_workspace(request_id: &str, workspace_id: &str) -> Self {
        Self {
            version: RECOVERY_VERSION,
            kind: TX_INIT_WORKSPACE.to_owned(),
            request_id: request_id.to_owned(),
            collection_id: None,
            workspace_id: Some(workspace_id.to_owned()),
        }
    }

    fn validate(self) -> Result<PendingTx, AppError> {
        if self.version != RECOVERY_VERSION {
            return Err(invalid_recovery_record());
        }
        match self.kind.as_str() {
            TX_CREATE_REQUEST => {
                let collection_id = self.collection_id.ok_or_else(invalid_recovery_record)?;
                if self.workspace_id.is_some()
                    || !is_safe_local_id(&collection_id)
                    || !is_safe_local_id(&self.request_id)
                    || !self.request_id.starts_with("req-")
                {
                    return Err(invalid_recovery_record());
                }
                Ok(PendingTx::CreateRequest {
                    collection_id,
                    request_id: self.request_id,
                })
            }
            TX_INIT_WORKSPACE => {
                let workspace_id = self.workspace_id.ok_or_else(invalid_recovery_record)?;
                if self.collection_id.is_some()
                    || !is_safe_local_id(&self.request_id)
                    || !self.request_id.starts_with("req-")
                    || !is_safe_local_id(&workspace_id)
                    || !workspace_id.starts_with("ws-")
                {
                    return Err(invalid_recovery_record());
                }
                Ok(PendingTx::InitWorkspace {
                    request_id: self.request_id,
                    workspace_id,
                })
            }
            _ => Err(invalid_recovery_record()),
        }
    }
}

/// True only for this application's atomic-write temporary file names:
/// `.<base>.<32 lowercase hex uuid>.tmp`, where `<base>` is a single plain file name.
/// User files such as `notes.tmp`, `.hidden.tmp` or malformed variants never match.
pub fn is_app_temp_file_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix('.') else {
        return false;
    };
    let Some(stem) = rest.strip_suffix(".tmp") else {
        return false;
    };
    let Some((base, suffix)) = stem.rsplit_once('.') else {
        return false;
    };
    if base.is_empty()
        || base.len() > 255
        || !base
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
    {
        return false;
    }
    suffix.len() == 32
        && suffix
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// True for response blob file names created by this application: `exec-<safe id>.bin`.
pub fn is_app_blob_file_name(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".bin") else {
        return false;
    };
    stem.starts_with("exec-") && is_safe_local_id(stem)
}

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
    lock_timeout: Duration,
    #[cfg(test)]
    fail_yaml_writes: Mutex<Option<usize>>,
}

/// Guard holding the in-process mutex and the cross-process OS lock on
/// `<workspace_root>/.apix/workspace.lock`. Dropping it releases the OS lock; process exit or
/// crash releases it automatically because the OS closes the file handle.
pub struct WorkspaceLockGuard<'a> {
    _process: std::sync::MutexGuard<'a, ()>,
    _file: fs::File,
}

impl FileWorkspaceRepository {
    pub fn new(root: PathBuf, ids: Arc<dyn IdGenerator>) -> Self {
        Self {
            root,
            ids,
            write_lock: Mutex::new(()),
            lock_timeout: DEFAULT_LOCK_TIMEOUT,
            #[cfg(test)]
            fail_yaml_writes: Mutex::new(None),
        }
    }

    pub fn with_lock_timeout(mut self, timeout: Duration) -> Self {
        self.lock_timeout = timeout;
        self
    }

    pub fn lock_timeout(&self) -> Duration {
        self.lock_timeout
    }

    #[cfg(test)]
    fn fail_yaml_writes_after(&self, allowed: usize) {
        if let Ok(mut remaining) = self.fail_yaml_writes.lock() {
            *remaining = Some(allowed);
        }
    }

    /// Acquires the workspace write lock: first serializes with other tasks in this process,
    /// then takes the OS-level exclusive lock with the configured timeout. If `.apix/` cannot
    /// be created or the lock file cannot be locked, this returns `STORAGE_ERROR`; it never
    /// falls back to an unlocked write.
    pub fn lock(&self) -> Result<WorkspaceLockGuard<'_>, AppError> {
        let process_guard = self
            .write_lock
            .lock()
            .map_err(|_| AppError::storage("Workspace lock is unavailable"))?;
        let file = self.acquire_os_lock()?;
        Ok(WorkspaceLockGuard {
            _process: process_guard,
            _file: file,
        })
    }

    fn acquire_os_lock(&self) -> Result<fs::File, AppError> {
        let state_dir = self.root.join(".apix");
        fs::create_dir_all(&state_dir)
            .map_err(|_| AppError::storage("Failed to create workspace state directory"))?;
        let lock_path = state_dir.join("workspace.lock");
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_path)
            .map_err(|_| AppError::storage("Failed to open workspace lock file"))?;
        let started = Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(file),
                Err(fs::TryLockError::WouldBlock) => {
                    let elapsed = started.elapsed();
                    if elapsed >= self.lock_timeout {
                        return Err(AppError::workspace_locked());
                    }
                    let remaining = self.lock_timeout.saturating_sub(elapsed);
                    std::thread::sleep(LOCK_POLL_INTERVAL.min(remaining));
                }
                Err(fs::TryLockError::Error(_)) => {
                    return Err(AppError::storage("Failed to lock workspace"));
                }
            }
        }
    }

    fn state_dir(&self) -> PathBuf {
        self.root.join(".apix")
    }

    fn journal_path(&self) -> PathBuf {
        self.state_dir().join(RECOVERY_RECORD_FILE)
    }

    fn read_journal(&self) -> Result<Option<PendingTx>, AppError> {
        let raw = match fs::read_to_string(self.journal_path()) {
            Ok(raw) => raw,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => {
                return Err(AppError::storage(
                    "Failed to read workspace recovery record",
                ))
            }
        };
        let record: PendingTransaction =
            serde_json::from_str(&raw).map_err(|_| invalid_recovery_record())?;
        Ok(Some(record.validate()?))
    }

    fn write_journal(&self, record: &PendingTransaction) -> Result<(), AppError> {
        let bytes = serde_json::to_vec_pretty(record)
            .map_err(|_| AppError::storage("Failed to encode workspace recovery record"))?;
        atomic_write(&self.journal_path(), &bytes)
    }

    fn remove_journal_if_exists(&self) -> Result<(), AppError> {
        match fs::remove_file(self.journal_path()) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(AppError::storage(
                "Failed to clear workspace recovery record",
            )),
        }
    }

    #[cfg(test)]
    fn write_yaml_checked<T: Serialize>(&self, path: &Path, value: &T) -> Result<(), AppError> {
        {
            let mut remaining = self
                .fail_yaml_writes
                .lock()
                .map_err(|_| AppError::storage("Workspace test injector lock failed"))?;
            if let Some(count) = remaining.as_mut() {
                if *count == 0 {
                    *remaining = None;
                    return Err(AppError::storage("Injected workspace write failure"));
                }
                *count -= 1;
            }
        }
        write_yaml_atomic(path, value)
    }

    #[cfg(not(test))]
    fn write_yaml_checked<T: Serialize>(&self, path: &Path, value: &T) -> Result<(), AppError> {
        write_yaml_atomic(path, value)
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

    fn seed_request(&self, request_id: &str) -> RequestFile {
        RequestFile::from_parts(
            request_id.to_owned(),
            self.ids.next_id("rev"),
            "GET".to_owned(),
            "http://127.0.0.1:8787/ok".to_owned(),
            &[],
            &[KeyValue::enabled("Accept", "application/json")],
            BodyKind::None,
            String::new(),
            RequestHooks::default(),
            30_000,
        )
    }

    fn seed_collection(&self, request_id: &str) -> CollectionFile {
        CollectionFile {
            format_version: WORKSPACE_FORMAT_VERSION,
            id: DEFAULT_COLLECTION_ID.to_owned(),
            name: "Default".to_owned(),
            request_ids: vec![request_id.to_owned()],
        }
    }

    fn workspace_file(&self, workspace_id: &str) -> WorkspaceFile {
        WorkspaceFile {
            format_version: WORKSPACE_FORMAT_VERSION,
            id: workspace_id.to_owned(),
            name: "Local Workspace".to_owned(),
            collections: vec![DEFAULT_COLLECTION_ID.to_owned()],
        }
    }

    fn prepare_workspace(&self) -> Result<(), AppError> {
        self.cleanup_workspace_temp_files();
        self.recover_pending_transaction()?;
        self.ensure_initialized()?;
        Ok(())
    }

    /// Best-effort removal of stale atomic-write temporary files left by this application.
    /// Runs while the workspace lock is held, so no other process can be mid-write.
    fn cleanup_workspace_temp_files(&self) {
        for path in collect_app_temp_files(&self.root) {
            let _ = fs::remove_file(path);
        }
    }

    fn recover_pending_transaction(&self) -> Result<(), AppError> {
        let Some(record) = self.read_journal()? else {
            return Ok(());
        };
        match record {
            PendingTx::InitWorkspace {
                request_id,
                workspace_id,
            } => self.recover_init_workspace(&request_id, &workspace_id),
            PendingTx::CreateRequest {
                collection_id,
                request_id,
            } => self.recover_create_request(&collection_id, &request_id),
        }
    }

    fn recover_init_workspace(&self, request_id: &str, workspace_id: &str) -> Result<(), AppError> {
        if self.workspace_path().exists() {
            // `apix.yaml` is the init commit point; a leftover record is stale.
            return self.remove_journal_if_exists();
        }
        fs::create_dir_all(self.collection_dir(DEFAULT_COLLECTION_ID).join("requests"))
            .map_err(|_| AppError::storage("Failed to create collection directory"))?;
        if self
            .read_request_file(DEFAULT_COLLECTION_ID, request_id)
            .is_err()
        {
            let seed = self.seed_request(request_id);
            self.write_yaml_checked(&self.request_path(DEFAULT_COLLECTION_ID, request_id), &seed)?;
        }
        let collection = self.seed_collection(request_id);
        self.write_yaml_checked(&self.collection_path(DEFAULT_COLLECTION_ID), &collection)?;
        let workspace = self.workspace_file(workspace_id);
        self.write_yaml_checked(&self.workspace_path(), &workspace)?;
        self.remove_journal_if_exists()
    }

    fn recover_create_request(
        &self,
        collection_id: &str,
        request_id: &str,
    ) -> Result<(), AppError> {
        match self.read_collection_file(collection_id) {
            Ok(mut collection) => {
                if collection.request_ids.iter().any(|id| id == request_id) {
                    if self.read_request_file(collection_id, request_id).is_ok() {
                        // Collection pointer + valid request file: the create committed.
                        return self.remove_journal_if_exists();
                    }
                    // Dangling reference created by this transaction: drop the reference and
                    // overwrite the collection atomically before clearing the record.
                    collection.request_ids.retain(|id| id != request_id);
                    self.write_yaml_checked(&self.collection_path(collection_id), &collection)?;
                    let _ = fs::remove_file(self.request_path(collection_id, request_id));
                    self.remove_journal_if_exists()
                } else {
                    // Not committed: remove the orphan request file to return to pre-operation
                    // state. If deletion fails the record is kept for the next open retry.
                    self.remove_request_file_for_rollback(collection_id, request_id)?;
                    self.remove_journal_if_exists()
                }
            }
            Err(_) => {
                // Collection missing/unreadable: drop the uncommitted file (best effort) and the
                // record; the normal open path surfaces the underlying collection error.
                let _ = fs::remove_file(self.request_path(collection_id, request_id));
                self.remove_journal_if_exists()
            }
        }
    }

    fn remove_request_file_for_rollback(
        &self,
        collection_id: &str,
        request_id: &str,
    ) -> Result<(), AppError> {
        match fs::remove_file(self.request_path(collection_id, request_id)) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(AppError::storage(
                "Failed to roll back uncommitted request file",
            )),
        }
    }

    fn ensure_initialized(&self) -> Result<(), AppError> {
        if self.workspace_path().exists() {
            return Ok(());
        }
        let request_id = self.ids.next_id("req");
        let workspace_id = self.ids.next_id("ws");
        let record = PendingTransaction::init_workspace(&request_id, &workspace_id);
        self.write_journal(&record)?;
        let result = (|| -> Result<(), AppError> {
            fs::create_dir_all(&self.root)
                .map_err(|_| AppError::storage("Failed to create workspace directory"))?;
            fs::create_dir_all(self.collection_dir(DEFAULT_COLLECTION_ID).join("requests"))
                .map_err(|_| AppError::storage("Failed to create collection directory"))?;
            let seed = self.seed_request(&request_id);
            self.write_yaml_checked(
                &self.request_path(DEFAULT_COLLECTION_ID, &request_id),
                &seed,
            )?;
            let collection = self.seed_collection(&request_id);
            self.write_yaml_checked(&self.collection_path(DEFAULT_COLLECTION_ID), &collection)?;
            let workspace = self.workspace_file(&workspace_id);
            self.write_yaml_checked(&self.workspace_path(), &workspace)?;
            Ok(())
        })();
        match result {
            Ok(()) => {
                // `apix.yaml` is durable: init committed. Journal cleanup is bookkeeping only;
                // a leftover record is cleared idempotently by the next open.
                let _ = self.remove_journal_if_exists();
                Ok(())
            }
            Err(error) => {
                if self.rollback_init(&request_id).is_ok() {
                    let _ = self.remove_journal_if_exists();
                }
                // If rollback fails, keep the recovery record so the next open finishes or
                // cleans deterministically using the recorded ids.
                Err(error)
            }
        }
    }

    fn rollback_init(&self, request_id: &str) -> Result<(), AppError> {
        let mut failed = false;
        if remove_file_if_exists(&self.request_path(DEFAULT_COLLECTION_ID, request_id)).is_err() {
            failed = true;
        }
        if remove_file_if_exists(&self.collection_path(DEFAULT_COLLECTION_ID)).is_err() {
            failed = true;
        }
        let collection_dir = self.collection_dir(DEFAULT_COLLECTION_ID);
        let _ = fs::remove_dir(collection_dir.join("requests"));
        let _ = fs::remove_dir(&collection_dir);
        if failed {
            Err(AppError::storage(
                "Failed to roll back incomplete workspace initialization",
            ))
        } else {
            Ok(())
        }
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
        self.prepare_workspace()?;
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
        // Read-only path: file replacements are atomic, so reads do not take the write lock.
        let (_, definition) = self.locate_request(id.as_str())?;
        Ok(definition)
    }

    async fn save_request(&self, draft: RequestDraft) -> Result<RequestDefinition, AppError> {
        let _guard = self.lock()?;
        self.prepare_workspace()?;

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
                self.write_yaml_checked(&self.request_path(&collection_id, &request_id), &file)?;
                Ok(definition_from_file(request_id, revision, file))
            }
            None => {
                let workspace = self.read_workspace_file()?;
                let collection_id = workspace
                    .collections
                    .first()
                    .cloned()
                    .unwrap_or_else(|| DEFAULT_COLLECTION_ID.to_owned());
                let mut collection = self.read_collection_file(&collection_id)?;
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
                let record = PendingTransaction::create_request(&collection_id, &request_id);
                self.write_journal(&record)?;
                let request_path = self.request_path(&collection_id, &request_id);
                let write_result = (|| -> Result<(), AppError> {
                    fs::create_dir_all(self.collection_dir(&collection_id).join("requests"))
                        .map_err(|_| AppError::storage("Failed to create request directory"))?;
                    self.write_yaml_checked(&request_path, &file)?;
                    collection.request_ids.push(request_id.clone());
                    self.write_yaml_checked(&self.collection_path(&collection_id), &collection)?;
                    Ok(())
                })();
                match write_result {
                    Ok(()) => {
                        // Collection now references the request: the create committed.
                        let _ = self.remove_journal_if_exists();
                        Ok(definition_from_file(request_id, revision, file))
                    }
                    Err(error) => {
                        // Roll back the uncommitted request file synchronously; if that fails,
                        // keep the recovery record for the next open to retry deterministically.
                        if remove_file_if_exists(&request_path).is_ok() {
                            let _ = self.remove_journal_if_exists();
                        }
                        Err(error)
                    }
                }
            }
        }
    }
}

fn definition_from_file(
    request_id: String,
    revision: String,
    file: RequestFile,
) -> RequestDefinition {
    RequestDefinition {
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
    }
}

fn remove_file_if_exists(path: &Path) -> std::io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// Recursively collects files whose names match this application's atomic-write temp pattern.
/// Symlinks are never followed and directories never match, so unrelated user files are kept.
pub(crate) fn collect_app_temp_files(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }
            if file_type.is_dir() {
                stack.push(entry.path());
            } else if file_type.is_file() {
                let name = entry.file_name();
                if let Some(name) = name.to_str() {
                    if is_app_temp_file_name(name) {
                        found.push(entry.path());
                    }
                }
            }
        }
    }
    found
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

    #[test]
    fn app_temp_and_blob_name_patterns_are_strict() {
        assert!(is_app_temp_file_name(
            ".apix.yaml.0123456789abcdef0123456789abcdef.tmp"
        ));
        assert!(is_app_temp_file_name(
            ".collection.yaml.abcdef0123456789abcdef0123456789.tmp"
        ));
        assert!(is_app_temp_file_name(
            ".pending-tx.json.00000000000000000000000000000000.tmp"
        ));
        assert!(!is_app_temp_file_name("notes.tmp"));
        assert!(!is_app_temp_file_name(".hidden.tmp"));
        assert!(!is_app_temp_file_name(".foo.tmp"));
        assert!(!is_app_temp_file_name(
            ".foo.0123456789abcdef0123456789abcdef.tmp.txt"
        ));
        assert!(!is_app_temp_file_name(
            ".foo.0123456789ABCDEF0123456789abcdef.tmp"
        ));
        assert!(!is_app_temp_file_name(
            ".foo.0123456789abcdef0123456789abcde.tmp"
        ));
        assert!(!is_app_temp_file_name(
            ".foo/bar.0123456789abcdef0123456789abcdef.tmp"
        ));
        assert!(is_app_blob_file_name("exec-abc123.bin"));
        assert!(!is_app_blob_file_name("exec-abc123.tmp"));
        assert!(!is_app_blob_file_name("exec-../evil.bin"));
        assert!(!is_app_blob_file_name("other.bin"));
    }

    #[tokio::test]
    async fn os_file_lock_conflict_returns_workspace_locked_without_writing() {
        let temp = TempDir::new().unwrap();
        let repo1 = repository(temp.path());
        repo1.open().await.unwrap();
        let seeded = repo1
            .save_request(sample_draft("GET", "http://127.0.0.1:8787/seed"))
            .await
            .unwrap();
        let collection_path = temp
            .path()
            .join("collections")
            .join(DEFAULT_COLLECTION_ID)
            .join("collection.yaml");
        let collection_before = fs::read(&collection_path).unwrap();
        let request_before = fs::read(
            temp.path()
                .join("collections")
                .join(DEFAULT_COLLECTION_ID)
                .join("requests")
                .join(format!("{}.yaml", seeded.id.0)),
        )
        .unwrap();
        let request_count_before = request_files(temp.path()).len();

        let guard = repo1.lock().unwrap();
        assert!(temp.path().join(".apix").join("workspace.lock").exists());
        let repo2 = repository(temp.path()).with_lock_timeout(Duration::from_millis(60));
        assert_eq!(repo2.lock_timeout(), Duration::from_millis(60));
        let error = repo2
            .save_request(sample_draft("GET", "http://127.0.0.1:8787/blocked"))
            .await
            .unwrap_err();
        assert_eq!(error.code, error_codes::WORKSPACE_LOCKED);
        assert!(error.retryable);
        assert_eq!(error.message, "Workspace is locked by another process");
        assert_eq!(fs::read(&collection_path).unwrap(), collection_before);
        assert_eq!(
            fs::read(
                temp.path()
                    .join("collections")
                    .join(DEFAULT_COLLECTION_ID)
                    .join("requests")
                    .join(format!("{}.yaml", seeded.id.0)),
            )
            .unwrap(),
            request_before
        );
        assert_eq!(request_files(temp.path()).len(), request_count_before);
        assert!(!temp
            .path()
            .join(".apix")
            .join(RECOVERY_RECORD_FILE)
            .exists());
        // open() is a write-capable path (recovery/init/cleanup), so it must also be blocked.
        let open_error = repo2.open().await.unwrap_err();
        assert_eq!(open_error.code, error_codes::WORKSPACE_LOCKED);
        drop(guard);
        // After the lock is released the same repository can write normally.
        repo2
            .save_request(sample_draft("GET", "http://127.0.0.1:8787/allowed"))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn uncreatable_or_unlockable_state_directory_fails_without_unlocked_fallback() {
        let temp = TempDir::new().unwrap();
        fs::create_dir_all(temp.path()).unwrap();
        fs::write(temp.path().join(".apix"), b"not a directory").unwrap();
        let repo = repository(temp.path());
        let error = repo.open().await.unwrap_err();
        assert_eq!(error.code, error_codes::STORAGE_ERROR);
        assert!(!temp.path().join("apix.yaml").exists());

        let temp2 = TempDir::new().unwrap();
        fs::create_dir_all(temp2.path().join(".apix").join("workspace.lock")).unwrap();
        let repo2 = repository(temp2.path());
        let error2 = repo2.open().await.unwrap_err();
        assert_eq!(error2.code, error_codes::STORAGE_ERROR);
        assert!(!temp2.path().join("apix.yaml").exists());
    }

    #[tokio::test]
    async fn stale_tmp_cleanup_only_removes_app_pattern_files() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let hex = "0123456789abcdef0123456789abcdef";
        let stale_paths = [
            temp.path().join(format!(".apix.yaml.{hex}.tmp")),
            temp.path()
                .join("collections")
                .join(DEFAULT_COLLECTION_ID)
                .join("requests")
                .join(format!(".req-x.yaml.{hex}.tmp")),
            temp.path()
                .join(".apix")
                .join(format!(".pending-tx.json.{hex}.tmp")),
        ];
        for path in &stale_paths {
            fs::write(path, b"stale").unwrap();
        }
        let keep_paths = [
            temp.path().join("notes.tmp"),
            temp.path().join(".hidden.tmp"),
            temp.path().join(format!(".foo.{hex}.tmp.txt")),
            temp.path().join(".foo.tmp"),
            temp.path().join("collection.yaml.tmp"),
        ];
        for path in &keep_paths {
            fs::write(path, b"keep").unwrap();
        }
        let dir_named_like_tmp = temp.path().join(format!(".dir.{hex}.tmp"));
        fs::create_dir_all(&dir_named_like_tmp).unwrap();

        let reopened = repository(temp.path());
        let view = reopened.open().await.unwrap();
        assert_eq!(view.requests.len(), 1);
        for path in &stale_paths {
            assert!(
                !path.exists(),
                "stale app temp file must be removed: {path:?}"
            );
        }
        for path in &keep_paths {
            assert!(path.exists(), "unrelated file must be kept: {path:?}");
        }
        assert!(dir_named_like_tmp.is_dir());
    }

    #[tokio::test]
    async fn create_request_write_failures_roll_back_without_orphans_or_journal() {
        for allowed_writes in [0usize, 1usize] {
            let temp = TempDir::new().unwrap();
            let repo = repository(temp.path());
            repo.open().await.unwrap();
            let collection_path = temp
                .path()
                .join("collections")
                .join(DEFAULT_COLLECTION_ID)
                .join("collection.yaml");
            let collection_before = fs::read(&collection_path).unwrap();
            let request_count_before = request_files(temp.path()).len();

            repo.fail_yaml_writes_after(allowed_writes);
            let error = repo
                .save_request(sample_draft("POST", "http://127.0.0.1:8787/new"))
                .await
                .unwrap_err();
            assert_eq!(error.code, error_codes::STORAGE_ERROR);
            assert_eq!(
                fs::read(&collection_path).unwrap(),
                collection_before,
                "collection must stay intact after failure at write {allowed_writes}"
            );
            assert_eq!(
                request_files(temp.path()).len(),
                request_count_before,
                "no orphan request file may remain after failure at write {allowed_writes}"
            );
            assert!(!repo.journal_path().exists());
            let leftovers: Vec<PathBuf> = collect_app_temp_files(temp.path());
            assert!(leftovers.is_empty(), "tmp files remained: {leftovers:?}");

            // Next save succeeds and reopens with valid YAML.
            let saved = repo
                .save_request(sample_draft("POST", "http://127.0.0.1:8787/new"))
                .await
                .unwrap();
            let reopened = repository(temp.path());
            assert_eq!(reopened.load_request(&saved.id).await.unwrap(), saved);
            assert_eq!(reopened.open().await.unwrap().requests.len(), 2);
        }
    }

    #[tokio::test]
    async fn interrupted_create_request_is_rolled_back_deterministically_on_open() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let collection_path = temp
            .path()
            .join("collections")
            .join(DEFAULT_COLLECTION_ID)
            .join("collection.yaml");
        let collection_before = fs::read(&collection_path).unwrap();
        // Crash between request file write and collection update.
        let orphan_id = "req-crashedorphan000000000000000001";
        let orphan = repo.seed_request(orphan_id);
        write_yaml_atomic(
            &repo.request_path(DEFAULT_COLLECTION_ID, orphan_id),
            &orphan,
        )
        .unwrap();
        let record = PendingTransaction::create_request(DEFAULT_COLLECTION_ID, orphan_id);
        repo.write_journal(&record).unwrap();

        let reopened = repository(temp.path());
        let view = reopened.open().await.unwrap();
        assert_eq!(view.requests.len(), 1);
        assert!(view.requests.iter().all(|item| item.id.0 != orphan_id));
        assert!(!repo.request_path(DEFAULT_COLLECTION_ID, orphan_id).exists());
        assert!(!repo.journal_path().exists());
        assert_eq!(fs::read(&collection_path).unwrap(), collection_before);
    }

    #[tokio::test]
    async fn committed_create_recovers_and_repairs_dangling_references() {
        // Case 1: collection references the request and the request file is valid -> committed.
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let committed_id = "req-crashedcommit00000000000000001";
        let committed = repo.seed_request(committed_id);
        write_yaml_atomic(
            &repo.request_path(DEFAULT_COLLECTION_ID, committed_id),
            &committed,
        )
        .unwrap();
        let mut collection = repo.read_collection_file(DEFAULT_COLLECTION_ID).unwrap();
        collection.request_ids.push(committed_id.to_owned());
        write_yaml_atomic(&repo.collection_path(DEFAULT_COLLECTION_ID), &collection).unwrap();
        repo.write_journal(&PendingTransaction::create_request(
            DEFAULT_COLLECTION_ID,
            committed_id,
        ))
        .unwrap();
        let reopened = repository(temp.path());
        let view = reopened.open().await.unwrap();
        assert_eq!(view.requests.len(), 2);
        assert!(view.requests.iter().any(|item| item.id.0 == committed_id));
        assert!(!repo.journal_path().exists());
        let loaded = reopened
            .load_request(&RequestId(committed_id.into()))
            .await
            .unwrap();
        // baseRevision conflict semantics still hold after recovery.
        let mut stale = sample_draft("GET", "http://127.0.0.1:8787/stale");
        stale.id = Some(loaded.id.clone());
        stale.base_revision = Some("rev-wrong".into());
        assert_eq!(
            reopened.save_request(stale).await.unwrap_err().code,
            error_codes::SAVE_CONFLICT
        );
        let mut edit = sample_draft("GET", "http://127.0.0.1:8787/edited");
        edit.id = Some(loaded.id.clone());
        edit.base_revision = Some(loaded.revision.clone());
        let saved = reopened.save_request(edit).await.unwrap();
        assert_ne!(saved.revision, loaded.revision);
        assert_eq!(reopened.load_request(&saved.id).await.unwrap(), saved);

        // Case 2: dangling reference with missing request file is repaired by dropping the ref.
        let temp2 = TempDir::new().unwrap();
        let repo2 = repository(temp2.path());
        repo2.open().await.unwrap();
        let dangling_id = "req-dangling0000000000000000000001";
        let mut collection2 = repo2.read_collection_file(DEFAULT_COLLECTION_ID).unwrap();
        collection2.request_ids.push(dangling_id.to_owned());
        write_yaml_atomic(&repo2.collection_path(DEFAULT_COLLECTION_ID), &collection2).unwrap();
        repo2
            .write_journal(&PendingTransaction::create_request(
                DEFAULT_COLLECTION_ID,
                dangling_id,
            ))
            .unwrap();
        let view2 = repository(temp2.path()).open().await.unwrap();
        assert_eq!(view2.requests.len(), 1);
        assert!(!repo2
            .request_path(DEFAULT_COLLECTION_ID, dangling_id)
            .exists());
        assert!(!repo2.journal_path().exists());
        let repaired = repo2.read_collection_file(DEFAULT_COLLECTION_ID).unwrap();
        assert!(!repaired.request_ids.iter().any(|id| id == dangling_id));
    }

    #[tokio::test]
    async fn rollback_failure_keeps_recovery_record_and_retries_on_next_open() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let blocked_id = "req-blockedrollback00000000000001";
        let blocked_path = repo.request_path(DEFAULT_COLLECTION_ID, blocked_id);
        fs::create_dir_all(&blocked_path).unwrap();
        fs::write(blocked_path.join("keep.txt"), b"x").unwrap();
        repo.write_journal(&PendingTransaction::create_request(
            DEFAULT_COLLECTION_ID,
            blocked_id,
        ))
        .unwrap();
        let error = repository(temp.path()).open().await.unwrap_err();
        assert_eq!(error.code, error_codes::STORAGE_ERROR);
        assert!(repo.journal_path().exists(), "recovery record must be kept");
        fs::remove_dir_all(&blocked_path).unwrap();
        let view = repository(temp.path()).open().await.unwrap();
        assert_eq!(view.requests.len(), 1);
        assert!(!repo.journal_path().exists());
    }

    #[tokio::test]
    async fn corrupt_or_untrusted_recovery_record_fails_explicitly_without_touching_yaml() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let apix_before = fs::read(repo.workspace_path()).unwrap();
        let collection_before = fs::read(repo.collection_path(DEFAULT_COLLECTION_ID)).unwrap();
        let request_path = request_files(temp.path())[0].clone();
        let request_before = fs::read(&request_path).unwrap();

        let invalid_records = [
            "{not json".to_owned(),
            r#"{"version":2,"kind":"createRequest","requestId":"req-abc","collectionId":"col-default"}"#.to_owned(),
            r#"{"version":1,"kind":"unknownKind","requestId":"req-abc","collectionId":"col-default"}"#.to_owned(),
            r#"{"version":1,"kind":"createRequest","requestId":"../../apix","collectionId":"col-default"}"#.to_owned(),
            r#"{"version":1,"kind":"createRequest","requestId":"req-abc","collectionId":"../evil"}"#.to_owned(),
            r#"{"version":1,"kind":"initWorkspace","requestId":"req-abc","workspaceId":"ws-ok","extra":true}"#.to_owned(),
        ];
        for record in invalid_records {
            fs::write(repo.journal_path(), record.as_bytes()).unwrap();
            let error = repository(temp.path()).open().await.unwrap_err();
            assert_eq!(error.code, error_codes::STORAGE_ERROR);
            assert_eq!(error.message, "Workspace recovery record is invalid");
            assert_eq!(fs::read(repo.workspace_path()).unwrap(), apix_before);
            assert_eq!(
                fs::read(repo.collection_path(DEFAULT_COLLECTION_ID)).unwrap(),
                collection_before
            );
            assert_eq!(fs::read(&request_path).unwrap(), request_before);
            assert_eq!(
                fs::read(repo.journal_path()).unwrap(),
                record.as_bytes(),
                "invalid record is left untouched for inspection"
            );
        }
    }

    #[tokio::test]
    async fn initialization_failure_rolls_back_and_rebuilds_cleanly_at_each_step() {
        for allowed_writes in 0..3usize {
            let temp = TempDir::new().unwrap();
            let repo = repository(temp.path());
            repo.fail_yaml_writes_after(allowed_writes);
            let error = repo.open().await.unwrap_err();
            assert_eq!(
                error.code,
                error_codes::STORAGE_ERROR,
                "init step {allowed_writes}"
            );
            assert!(!temp.path().join("apix.yaml").exists());
            assert!(!temp
                .path()
                .join("collections")
                .join(DEFAULT_COLLECTION_ID)
                .join("collection.yaml")
                .exists());
            assert!(request_files(temp.path()).is_empty());
            assert!(!repo.journal_path().exists());
            assert!(collect_app_temp_files(temp.path()).is_empty());

            let reopened = repository(temp.path());
            let view = reopened.open().await.unwrap();
            assert_eq!(view.requests.len(), 1);
            assert!(temp.path().join("apix.yaml").exists());
            assert!(!repo.journal_path().exists());
        }
    }

    #[tokio::test]
    async fn interrupted_initialization_completes_deterministically_on_next_open() {
        // Interrupted after request file only.
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        let request_id = "req-initcrash000000000000000000001";
        let workspace_id = "ws-initcrash0000000000000000000001";
        fs::create_dir_all(repo.collection_dir(DEFAULT_COLLECTION_ID).join("requests")).unwrap();
        let seed = repo.seed_request(request_id);
        write_yaml_atomic(&repo.request_path(DEFAULT_COLLECTION_ID, request_id), &seed).unwrap();
        let request_bytes_before =
            fs::read(repo.request_path(DEFAULT_COLLECTION_ID, request_id)).unwrap();
        repo.write_journal(&PendingTransaction::init_workspace(
            request_id,
            workspace_id,
        ))
        .unwrap();
        assert!(!temp.path().join("apix.yaml").exists());
        let view = repository(temp.path()).open().await.unwrap();
        assert_eq!(view.requests.len(), 1);
        assert_eq!(view.requests[0].id.0, request_id);
        assert_eq!(view.workspace_id, workspace_id);
        assert_eq!(
            fs::read(repo.request_path(DEFAULT_COLLECTION_ID, request_id)).unwrap(),
            request_bytes_before,
            "existing seed request must be reused"
        );
        assert!(!repo.journal_path().exists());
        let yaml = fs::read_to_string(repo.workspace_path()).unwrap();
        assert!(yaml.contains(workspace_id));

        // Interrupted after request + collection (apix.yaml absent).
        let temp2 = TempDir::new().unwrap();
        let repo2 = repository(temp2.path());
        let request_id2 = "req-initcrash000000000000000000002";
        let workspace_id2 = "ws-initcrash0000000000000000000002";
        fs::create_dir_all(repo2.collection_dir(DEFAULT_COLLECTION_ID).join("requests")).unwrap();
        let seed2 = repo2.seed_request(request_id2);
        write_yaml_atomic(
            &repo2.request_path(DEFAULT_COLLECTION_ID, request_id2),
            &seed2,
        )
        .unwrap();
        let collection2 = repo2.seed_collection(request_id2);
        write_yaml_atomic(&repo2.collection_path(DEFAULT_COLLECTION_ID), &collection2).unwrap();
        repo2
            .write_journal(&PendingTransaction::init_workspace(
                request_id2,
                workspace_id2,
            ))
            .unwrap();
        let view2 = repository(temp2.path()).open().await.unwrap();
        assert_eq!(view2.requests.len(), 1);
        assert_eq!(view2.requests[0].id.0, request_id2);
        assert_eq!(view2.workspace_id, workspace_id2);
        assert!(!repo2.journal_path().exists());
    }

    #[tokio::test]
    async fn stale_init_record_with_committed_workspace_is_cleared_without_rewriting() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let apix_before = fs::read(repo.workspace_path()).unwrap();
        let collection_before = fs::read(repo.collection_path(DEFAULT_COLLECTION_ID)).unwrap();
        repo.write_journal(&PendingTransaction::init_workspace(
            "req-ignored0000000000000000000001",
            "ws-ignored00000000000000000000001",
        ))
        .unwrap();
        let view = repository(temp.path()).open().await.unwrap();
        assert_eq!(view.requests.len(), 1);
        assert_eq!(fs::read(repo.workspace_path()).unwrap(), apix_before);
        assert_eq!(
            fs::read(repo.collection_path(DEFAULT_COLLECTION_ID)).unwrap(),
            collection_before
        );
        assert!(!repo.journal_path().exists());
    }
}
