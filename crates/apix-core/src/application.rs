//! Application use cases: workspace, save, execute, cancel, history and body reads.
//! This layer works only with domain models and ports; it never touches IPC DTOs,
//! Tauri, SQLite or reqwest directly.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use futures_util::StreamExt;
use tokio::sync::{watch, Mutex};
use tokio::time::Instant;

use crate::domain::limits;
use crate::domain::{
    self, error_codes, AppError, AuthConfig, AuthConfigCreate, AuthConfigDraft, AuthConfigList,
    AuthConfigView, AuthId, BodySlice, CancelOutcomeKind, CancelResult, Environment,
    EnvironmentDraft, EnvironmentId, EnvironmentList, EnvironmentListView, EnvironmentVariableKind,
    EnvironmentVariableView, EnvironmentView, ExecutionEvent, ExecutionEventKind, ExecutionId,
    ExecutionRecord, ExecutionStatus, FieldIssue, HistoryPage, KeyValue, RequestDefinition,
    RequestDraft, RequestId, RequestPlacement, SavedExample, SavedExampleDraft, SavedExampleList,
    SecretCleanupRecord, Timestamp, WorkspaceView,
};
use crate::execution::{prepare_snapshot, ExecutionAuth, ExecutionSnapshot, PreviewState};
use crate::ports::{
    ApplicationDeps, BlobWriter, Clock, EventSink, TransportError, TransportRequest,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Health {
    pub timestamp: Timestamp,
}

pub fn health(clock: &impl Clock) -> Health {
    Health {
        timestamp: clock.now(),
    }
}

#[derive(Clone)]
pub struct Application {
    inner: Arc<Inner>,
}

struct Inner {
    deps: ApplicationDeps,
    registry: Mutex<Registry>,
}

#[derive(Default)]
struct Registry {
    entries: HashMap<String, ActiveExecution>,
}

struct ActiveExecution {
    cancel: CancelFlag,
    state: ActiveState,
    blob_ref: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveState {
    Running,
    Cancelling,
    Finished,
}

#[derive(Clone)]
struct CancelFlag {
    sender: Arc<watch::Sender<bool>>,
}

impl CancelFlag {
    fn pair() -> (Self, watch::Receiver<bool>) {
        let (sender, receiver) = watch::channel(false);
        (
            Self {
                sender: Arc::new(sender),
            },
            receiver,
        )
    }

    fn cancel(&self) {
        let _ = self.sender.send(true);
    }
}

async fn wait_cancel(mut receiver: watch::Receiver<bool>) {
    if *receiver.borrow() {
        return;
    }
    loop {
        if receiver.changed().await.is_err() {
            return;
        }
        if *receiver.borrow() {
            return;
        }
    }
}

impl Application {
    pub fn new(deps: ApplicationDeps) -> Self {
        Self {
            inner: Arc::new(Inner {
                deps,
                registry: Mutex::new(Registry::default()),
            }),
        }
    }

    pub async fn workspace_open(&self) -> Result<WorkspaceView, AppError> {
        self.inner.deps.workspace.open().await
    }

    pub async fn request_load(&self, id: &str) -> Result<RequestDefinition, AppError> {
        if !domain::is_safe_local_id(id) || !id.starts_with("req-") {
            return Err(AppError::validation(
                "Invalid request id",
                vec![FieldIssue::new("requestId", "Invalid request identifier")],
            ));
        }
        self.inner
            .deps
            .workspace
            .load_request(&RequestId(id.to_owned()))
            .await
    }

    pub async fn request_save(&self, draft: RequestDraft) -> Result<RequestDefinition, AppError> {
        self.request_save_with_placement(draft, None).await
    }

    pub async fn request_save_with_placement(
        &self,
        mut draft: RequestDraft,
        placement: Option<RequestPlacement>,
    ) -> Result<RequestDefinition, AppError> {
        draft.method = domain::normalize_method(&draft.method);
        domain::normalize_request_extension_fields(&mut draft);
        if let Some(name) = draft.name.take() {
            match domain::normalize_request_name(&name) {
                Ok(trimmed) => draft.name = Some(trimmed),
                Err(issue) => {
                    return Err(AppError::validation(
                        "Request validation failed",
                        vec![issue],
                    ))
                }
            }
        }
        if placement.is_some() && draft.id.is_some() {
            return Err(AppError::validation(
                "Request validation failed",
                vec![FieldIssue::new(
                    "placement",
                    "placement is only allowed when creating a new request",
                )],
            ));
        }
        let variables = self
            .inner
            .deps
            .workspace
            .active_environment_variables()
            .await?;
        let resolved_request = domain::resolve_request_draft_variables(
            &draft,
            &variables,
            self.inner.deps.keychain.as_ref(),
        )?;
        let resolved = resolved_request.draft;
        let mut issues = domain::validate_request_content(&resolved);
        match (&draft.id, &draft.base_revision) {
            (Some(id), _) => {
                if !domain::is_safe_local_id(id.as_str()) || !id.as_str().starts_with("req-") {
                    issues.push(FieldIssue::new(
                        "id",
                        "Request id must be a stable req- identifier containing only ASCII letters, digits, '-' or '_'",
                    ));
                }
                if draft.base_revision.as_deref().is_none_or(str::is_empty) {
                    issues.push(FieldIssue::new(
                        "baseRevision",
                        "baseRevision is required when saving an existing request",
                    ));
                }
            }
            (None, Some(_)) => issues.push(FieldIssue::new(
                "baseRevision",
                "baseRevision must be absent when creating a new request",
            )),
            (None, None) => {}
        }
        if !issues.is_empty() {
            return Err(AppError::validation("Request validation failed", issues));
        }
        match domain::normalize_auth_ref(draft.auth_ref.clone()) {
            Ok(normalized) => {
                draft.auth_ref = normalized.as_ref().map(|id| id.as_str().to_owned());
                if let Some(auth_id) = normalized {
                    let config = self.inner.deps.workspace.load_auth_config(&auth_id).await?;
                    let conflicts =
                        domain::validate_auth_header_conflict(&resolved.headers, &config);
                    if !conflicts.is_empty() {
                        return Err(AppError::validation("Request validation failed", conflicts));
                    }
                }
            }
            Err(issue) => {
                return Err(AppError::validation(
                    "Request validation failed",
                    vec![issue],
                ))
            }
        }
        self.inner
            .deps
            .workspace
            .save_request_with_placement(draft, placement)
            .await
    }

    pub async fn delete_request(&self, id: &str) -> Result<WorkspaceView, AppError> {
        if !domain::is_safe_local_id(id) || !id.starts_with("req-") {
            return Err(AppError::validation(
                "Invalid request id",
                vec![FieldIssue::new("requestId", "Invalid request identifier")],
            ));
        }
        self.inner
            .deps
            .workspace
            .delete_request(&RequestId(id.to_owned()))
            .await
    }

    fn validate_request_id_value(request_id: &str) -> Result<(), AppError> {
        if !domain::is_safe_local_id(request_id) || !request_id.starts_with("req-") {
            return Err(AppError::validation(
                "Invalid request id",
                vec![FieldIssue::new("requestId", "Invalid request identifier")],
            ));
        }
        Ok(())
    }

    fn validate_example_id_value(example_id: &str) -> Result<(), AppError> {
        if !domain::is_safe_example_id(example_id) {
            return Err(AppError::validation(
                "Invalid example id",
                vec![FieldIssue::new(
                    "exampleId",
                    "Example id must be ex- followed by 32 lowercase hexadecimal characters",
                )],
            ));
        }
        Ok(())
    }

    pub async fn example_list(&self, request_id: &str) -> Result<SavedExampleList, AppError> {
        Self::validate_request_id_value(request_id)?;
        self.inner
            .deps
            .workspace
            .list_examples(&RequestId(request_id.to_owned()))
            .await
    }

    pub async fn example_load(
        &self,
        request_id: &str,
        example_id: &str,
    ) -> Result<SavedExample, AppError> {
        Self::validate_request_id_value(request_id)?;
        Self::validate_example_id_value(example_id)?;
        self.inner
            .deps
            .workspace
            .load_example(&RequestId(request_id.to_owned()), example_id)
            .await
    }

    pub async fn example_delete(
        &self,
        request_id: &str,
        example_id: &str,
    ) -> Result<SavedExampleList, AppError> {
        Self::validate_request_id_value(request_id)?;
        Self::validate_example_id_value(example_id)?;
        self.inner
            .deps
            .workspace
            .delete_example(&RequestId(request_id.to_owned()), example_id)
            .await
    }

    /// Saves an example using the same request-content validation pipeline as `request_save`
    /// (variable resolution, method/URL/header/form/timeout checks, auth existence and header
    /// conflicts). The stored request snapshot keeps the unresolved template.
    pub async fn example_save(
        &self,
        mut draft: SavedExampleDraft,
    ) -> Result<SavedExample, AppError> {
        Self::validate_request_id_value(&draft.request_id)?;
        if let Some(id) = &draft.id {
            if !domain::is_safe_example_id(id) {
                return Err(AppError::validation(
                    "Saved example validation failed",
                    vec![FieldIssue::new(
                        "id",
                        "Example id must be ex- followed by 32 lowercase hexadecimal characters",
                    )],
                ));
            }
        }
        let name = domain::normalize_example_name(&draft.name).map_err(|issue| {
            AppError::validation("Saved example validation failed", vec![issue])
        })?;
        draft.name = name;
        draft.request.method = domain::normalize_method(&draft.request.method);
        domain::normalize_saved_example_request_extensions(&mut draft.request);
        let request_draft = draft.request.to_request_draft();
        let variables = self
            .inner
            .deps
            .workspace
            .active_environment_variables()
            .await?;
        let resolved = domain::resolve_request_draft_variables(
            &request_draft,
            &variables,
            self.inner.deps.keychain.as_ref(),
        )?
        .draft;
        let issues = domain::validate_request_content(&resolved);
        if !issues.is_empty() {
            return Err(AppError::validation(
                "Saved example validation failed",
                issues,
            ));
        }
        match domain::normalize_auth_ref(draft.request.auth_ref.clone()) {
            Ok(normalized) => {
                draft.request.auth_ref = normalized.as_ref().map(|id| id.as_str().to_owned());
                if let Some(auth_id) = normalized {
                    let config = self.inner.deps.workspace.load_auth_config(&auth_id).await?;
                    let conflicts =
                        domain::validate_auth_header_conflict(&resolved.headers, &config);
                    if !conflicts.is_empty() {
                        return Err(AppError::validation(
                            "Saved example validation failed",
                            conflicts,
                        ));
                    }
                }
            }
            Err(issue) => {
                return Err(AppError::validation(
                    "Saved example validation failed",
                    vec![issue],
                ))
            }
        }
        if let Some(response) = &draft.response {
            let issues = domain::validate_saved_example_response(response);
            if !issues.is_empty() {
                return Err(AppError::validation(
                    "Saved example validation failed",
                    issues,
                ));
            }
        }
        if draft.id.is_none() && draft.base_revision.is_some() {
            return Err(AppError::example_conflict(None));
        }
        self.inner.deps.workspace.save_example(draft).await
    }

    fn validate_collection_id(collection_id: &str) -> Result<(), AppError> {
        if !domain::is_safe_collection_id(collection_id) {
            return Err(AppError::validation(
                "Collection validation failed",
                vec![FieldIssue::new(
                    "collectionId",
                    "Collection id must be col- followed by 32 lowercase hex characters",
                )],
            ));
        }
        Ok(())
    }

    fn validate_folder_id(field: &str, folder_id: &str) -> Result<(), AppError> {
        if !domain::is_safe_folder_id(folder_id) {
            return Err(AppError::validation(
                "Folder validation failed",
                vec![FieldIssue::new(
                    field,
                    "Folder id must be fld- followed by 32 lowercase hex characters",
                )],
            ));
        }
        Ok(())
    }

    fn normalize_name(
        raw: &str,
        normalizer: fn(&str) -> Result<String, FieldIssue>,
    ) -> Result<String, AppError> {
        normalizer(raw)
            .map_err(|issue| AppError::validation("Collection validation failed", vec![issue]))
    }

    pub async fn collection_create(&self, name: String) -> Result<WorkspaceView, AppError> {
        let name = Self::normalize_name(&name, domain::normalize_collection_name)?;
        self.inner.deps.workspace.create_collection(name).await
    }

    pub async fn collection_update(
        &self,
        collection_id: &str,
        name: String,
        base_revision: Option<String>,
    ) -> Result<WorkspaceView, AppError> {
        Self::validate_collection_id(collection_id)?;
        let name = Self::normalize_name(&name, domain::normalize_collection_name)?;
        self.inner
            .deps
            .workspace
            .update_collection(collection_id, name, base_revision)
            .await
    }

    pub async fn collection_delete(&self, collection_id: &str) -> Result<WorkspaceView, AppError> {
        Self::validate_collection_id(collection_id)?;
        self.inner
            .deps
            .workspace
            .delete_collection(collection_id)
            .await
    }

    pub async fn folder_create(
        &self,
        collection_id: &str,
        parent_folder_id: Option<String>,
        name: String,
        base_revision: Option<String>,
    ) -> Result<WorkspaceView, AppError> {
        Self::validate_collection_id(collection_id)?;
        if let Some(parent) = parent_folder_id.as_deref() {
            Self::validate_folder_id("parentFolderId", parent)?;
        }
        let name = Self::normalize_name(&name, domain::normalize_folder_name)?;
        self.inner
            .deps
            .workspace
            .create_folder(collection_id, parent_folder_id, name, base_revision)
            .await
    }

    pub async fn folder_update(
        &self,
        collection_id: &str,
        folder_id: &str,
        name: String,
        base_revision: Option<String>,
    ) -> Result<WorkspaceView, AppError> {
        Self::validate_collection_id(collection_id)?;
        Self::validate_folder_id("folderId", folder_id)?;
        let name = Self::normalize_name(&name, domain::normalize_folder_name)?;
        self.inner
            .deps
            .workspace
            .update_folder(collection_id, folder_id, name, base_revision)
            .await
    }

    pub async fn folder_delete(
        &self,
        collection_id: &str,
        folder_id: &str,
        base_revision: Option<String>,
    ) -> Result<WorkspaceView, AppError> {
        Self::validate_collection_id(collection_id)?;
        Self::validate_folder_id("folderId", folder_id)?;
        self.inner
            .deps
            .workspace
            .delete_folder(collection_id, folder_id, base_revision)
            .await
    }

    pub async fn tree_move(
        &self,
        collection_id: &str,
        node_kind: &str,
        node_id: &str,
        target_parent_folder_id: Option<String>,
        target_index: usize,
        base_revision: Option<String>,
    ) -> Result<WorkspaceView, AppError> {
        Self::validate_collection_id(collection_id)?;
        match node_kind {
            "folder" => Self::validate_folder_id("nodeId", node_id)?,
            "request" => {
                if !domain::is_safe_local_id(node_id) || !node_id.starts_with("req-") {
                    return Err(AppError::validation(
                        "Tree move validation failed",
                        vec![FieldIssue::new("nodeId", "Invalid request identifier")],
                    ));
                }
            }
            _ => {
                return Err(AppError::validation(
                    "Tree move validation failed",
                    vec![FieldIssue::new(
                        "nodeKind",
                        "nodeKind must be folder or request",
                    )],
                ))
            }
        }
        if let Some(parent) = target_parent_folder_id.as_deref() {
            Self::validate_folder_id("targetParentFolderId", parent)?;
        }
        if target_index > limits::MAX_COLLECTION_NODES {
            return Err(AppError::validation(
                "Tree move validation failed",
                vec![FieldIssue::new(
                    "targetIndex",
                    "targetIndex is out of bounds",
                )],
            ));
        }
        self.inner
            .deps
            .workspace
            .move_tree_node(
                collection_id,
                node_kind,
                node_id,
                target_parent_folder_id,
                target_index,
                base_revision,
            )
            .await
    }

    pub async fn environment_list(&self) -> Result<EnvironmentListView, AppError> {
        let _ = self.retry_pending_secret_cleanup().await;
        let list = self.inner.deps.workspace.list_environments().await?;
        self.environment_views(list)
    }

    pub async fn environment_create(&self, name: String) -> Result<EnvironmentListView, AppError> {
        let issues = domain::validate_new_environment(&name);
        if !issues.is_empty() {
            return Err(AppError::validation(
                "Environment validation failed",
                issues,
            ));
        }
        self.inner.deps.workspace.create_environment(name).await?;
        self.environment_list().await
    }

    pub async fn environment_update(
        &self,
        draft: EnvironmentDraft,
    ) -> Result<EnvironmentListView, AppError> {
        if !domain::is_safe_environment_id(draft.id.as_str()) {
            return Err(AppError::validation(
                "Environment validation failed",
                vec![FieldIssue::new(
                    "environmentId",
                    "Environment id must be a stable env- identifier containing only ASCII letters, digits, '-' or '_'",
                )],
            ));
        }
        let variables = domain::prepare_environment_variables(&draft.id, &draft.variables)
            .map_err(|issues| AppError::validation("Environment validation failed", issues))?;
        let normalized = EnvironmentDraft {
            id: draft.id,
            name: draft.name,
            variables,
            base_revision: draft.base_revision,
        };
        let issues = domain::validate_environment_draft(&normalized);
        if !issues.is_empty() {
            return Err(AppError::validation(
                "Environment validation failed",
                issues,
            ));
        }
        let previous = self
            .inner
            .deps
            .workspace
            .load_environment(&normalized.id)
            .await
            .ok();
        let new_accounts: BTreeSet<String> = normalized
            .variables
            .iter()
            .filter_map(|variable| variable.secret_ref.as_ref())
            .map(|secret_ref| secret_ref.account().to_owned())
            .collect();
        let list = self
            .inner
            .deps
            .workspace
            .update_environment(normalized)
            .await?;
        if let Some(previous) = previous {
            let removed: Vec<String> = previous
                .variables
                .iter()
                .filter_map(|variable| variable.secret_ref.as_ref())
                .map(|secret_ref| secret_ref.account().to_owned())
                .filter(|account| !new_accounts.contains(account))
                .collect();
            if !removed.is_empty() {
                // Renamed/removed/type-changed secret variables are not silently migrated: the
                // old keychain entry is deleted and the new variable must be configured again.
                self.cleanup_removed_secret_accounts(&removed).await;
            }
        }
        self.environment_views(list)
    }

    pub async fn environment_delete(
        &self,
        id: &EnvironmentId,
    ) -> Result<EnvironmentListView, AppError> {
        if !domain::is_safe_environment_id(id.as_str()) {
            return Err(AppError::validation(
                "Invalid environment id",
                vec![FieldIssue::new(
                    "environmentId",
                    "Invalid environment identifier",
                )],
            ));
        }
        let previous = self.inner.deps.workspace.load_environment(id).await.ok();
        let list = self.inner.deps.workspace.delete_environment(id).await?;
        if let Some(environment) = previous {
            self.cleanup_deleted_environment_secrets(&environment).await;
        }
        self.environment_views(list)
    }

    pub async fn environment_set_active(
        &self,
        id: &EnvironmentId,
    ) -> Result<EnvironmentListView, AppError> {
        if !domain::is_safe_environment_id(id.as_str()) {
            return Err(AppError::validation(
                "Invalid environment id",
                vec![FieldIssue::new(
                    "environmentId",
                    "Invalid environment identifier",
                )],
            ));
        }
        let list = self.inner.deps.workspace.set_active_environment(id).await?;
        self.environment_views(list)
    }

    /// Writes/overwrites the keychain secret for one saved secret variable. The plaintext value
    /// is passed straight to the keychain port and never persisted, logged or echoed.
    pub async fn environment_set_secret(
        &self,
        id: &EnvironmentId,
        key: &str,
        value: &str,
    ) -> Result<EnvironmentListView, AppError> {
        let secret_ref = self.locate_secret_variable(id, key).await?;
        if !domain::is_valid_secret_value(value) {
            return Err(AppError::validation(
                "Environment validation failed",
                vec![FieldIssue::new(
                    "value",
                    "Secret value must be 1-4096 bytes and must not contain NUL, CR or LF",
                )],
            ));
        }
        self.inner
            .deps
            .keychain
            .set_secret(secret_ref.account(), value)
            .map_err(domain::keychain_error_to_app)?;
        self.environment_list().await
    }

    /// Clears the keychain secret for one saved secret variable; missing entries are idempotent.
    pub async fn environment_clear_secret(
        &self,
        id: &EnvironmentId,
        key: &str,
    ) -> Result<EnvironmentListView, AppError> {
        let secret_ref = self.locate_secret_variable(id, key).await?;
        match self.inner.deps.keychain.delete_secret(secret_ref.account()) {
            Ok(()) | Err(domain::KeychainError::NotFound) => {}
            Err(error) => return Err(domain::keychain_error_to_app(error)),
        }
        self.environment_list().await
    }

    async fn locate_secret_variable(
        &self,
        id: &EnvironmentId,
        key: &str,
    ) -> Result<domain::SecretRef, AppError> {
        if !domain::is_safe_environment_id(id.as_str()) {
            return Err(AppError::validation(
                "Invalid environment id",
                vec![FieldIssue::new(
                    "environmentId",
                    "Invalid environment identifier",
                )],
            ));
        }
        if !domain::is_valid_variable_name(key) {
            return Err(AppError::validation(
                "Environment validation failed",
                vec![FieldIssue::new(
                    "key",
                    "Variable names must start with an ASCII letter or '_' and contain only ASCII letters, digits and '_'",
                )],
            ));
        }
        let environment = self.inner.deps.workspace.load_environment(id).await?;
        let variable = environment
            .variables
            .iter()
            .find(|variable| {
                variable.key == key && variable.value_kind == EnvironmentVariableKind::Secret
            })
            .ok_or_else(|| {
                AppError::validation(
                    "Environment validation failed",
                    vec![FieldIssue::new(
                        "key",
                        "Secret variable was not found in this environment",
                    )],
                )
            })?;
        domain::build_secret_ref(&environment.id, &variable.key)
            .map_err(|_| AppError::storage("Environment secret reference is invalid"))
    }

    fn environment_views(&self, list: EnvironmentList) -> Result<EnvironmentListView, AppError> {
        let mut environments = Vec::with_capacity(list.environments.len());
        for environment in list.environments {
            let mut variables = Vec::with_capacity(environment.variables.len());
            for variable in environment.variables {
                let secret_configured = match (&variable.value_kind, &variable.secret_ref) {
                    (EnvironmentVariableKind::Secret, Some(secret_ref)) => self
                        .inner
                        .deps
                        .keychain
                        .get_secret(secret_ref.account())
                        .is_ok(),
                    _ => false,
                };
                variables.push(EnvironmentVariableView {
                    variable,
                    secret_configured,
                });
            }
            environments.push(EnvironmentView {
                id: environment.id,
                name: environment.name,
                revision: environment.revision,
                variables,
            });
        }
        Ok(EnvironmentListView {
            environments,
            active_environment_id: list.active_environment_id,
        })
    }

    /// Best-effort cleanup of a deleted environment's keychain entries: canonical accounts plus
    /// prefix `env/<envId>/`. Failures are recorded in the cleanup ledger (accounts/prefixes
    /// only, never values) and retried by later environment/auth list calls.
    async fn cleanup_deleted_environment_secrets(&self, environment: &Environment) {
        let prefix = domain::env_secret_account_prefix(&environment.id);
        let mut accounts: BTreeSet<String> = environment
            .variables
            .iter()
            .filter_map(|variable| variable.secret_ref.as_ref())
            .map(|secret_ref| secret_ref.account().to_owned())
            .collect();
        let list_result = self.inner.deps.keychain.list_accounts();
        let list_failed = list_result.is_err();
        if let Ok(list) = list_result {
            for account in list {
                if account.starts_with(&prefix) {
                    accounts.insert(account);
                }
            }
        }
        let mut failed_accounts = Vec::new();
        for account in accounts {
            match self.inner.deps.keychain.delete_secret(&account) {
                Ok(()) | Err(domain::KeychainError::NotFound) => {}
                Err(_) => failed_accounts.push(account),
            }
        }
        if list_failed || !failed_accounts.is_empty() {
            self.record_secret_cleanup(Some(&prefix), &failed_accounts)
                .await;
        }
    }

    async fn cleanup_removed_secret_accounts(&self, accounts: &[String]) {
        let mut failed_accounts = Vec::new();
        for account in accounts {
            match self.inner.deps.keychain.delete_secret(account) {
                Ok(()) | Err(domain::KeychainError::NotFound) => {}
                Err(_) => failed_accounts.push(account.clone()),
            }
        }
        if !failed_accounts.is_empty() {
            self.record_secret_cleanup(None, &failed_accounts).await;
        }
    }

    async fn record_secret_cleanup(&self, prefix: Option<&str>, failed_accounts: &[String]) {
        let mut record = self
            .inner
            .deps
            .workspace
            .load_secret_cleanup()
            .await
            .unwrap_or_default();
        if let Some(prefix) = prefix {
            if !record.prefixes.iter().any(|item| item == prefix) {
                record.prefixes.push(prefix.to_owned());
            }
        }
        for account in failed_accounts {
            if !record.accounts.iter().any(|item| item == account) {
                record.accounts.push(account.clone());
            }
        }
        let _ = self.inner.deps.workspace.save_secret_cleanup(&record).await;
    }

    pub async fn auth_list(&self) -> Result<AuthConfigList, AppError> {
        let _ = self.retry_pending_secret_cleanup().await;
        let configs = self.inner.deps.workspace.list_auth_configs().await?;
        self.auth_views(configs).await
    }

    pub async fn auth_create(&self, create: AuthConfigCreate) -> Result<AuthConfigList, AppError> {
        let issues = domain::validate_auth_config_create(&create);
        if !issues.is_empty() {
            return Err(AppError::validation(
                "Authentication validation failed",
                issues,
            ));
        }
        self.inner.deps.workspace.create_auth_config(create).await?;
        self.auth_list().await
    }

    pub async fn auth_update(&self, draft: AuthConfigDraft) -> Result<AuthConfigList, AppError> {
        let issues = domain::validate_auth_config_draft(&draft);
        if !issues.is_empty() {
            return Err(AppError::validation(
                "Authentication validation failed",
                issues,
            ));
        }
        self.inner.deps.workspace.update_auth_config(draft).await?;
        self.auth_list().await
    }

    pub async fn auth_delete(&self, id: &AuthId) -> Result<AuthConfigList, AppError> {
        if !domain::is_safe_auth_id(id.as_str()) {
            return Err(AppError::validation(
                "Invalid authentication id",
                vec![FieldIssue::new(
                    "authId",
                    "Invalid authentication identifier",
                )],
            ));
        }
        let deleted = self.inner.deps.workspace.delete_auth_config(id).await?;
        self.cleanup_deleted_auth_secrets(&deleted).await;
        self.auth_list().await
    }

    /// Writes/overwrites the secret for one auth configuration. The plaintext value is never
    /// returned, logged, stored in workspace files or echoed in errors.
    pub async fn auth_set_secret(
        &self,
        id: &AuthId,
        value: &str,
    ) -> Result<AuthConfigList, AppError> {
        if !domain::is_safe_auth_id(id.as_str()) {
            return Err(AppError::validation(
                "Invalid authentication id",
                vec![FieldIssue::new(
                    "authId",
                    "Invalid authentication identifier",
                )],
            ));
        }
        if !domain::is_valid_secret_value(value) {
            return Err(AppError::validation(
                "Authentication validation failed",
                vec![FieldIssue::new(
                    "value",
                    "Secret value must be 1-4096 bytes and must not contain NUL, CR or LF",
                )],
            ));
        }
        let config = self.inner.deps.workspace.load_auth_config(id).await?;
        self.inner
            .deps
            .keychain
            .set_secret(config.secret_ref().account(), value)
            .map_err(domain::keychain_error_to_app)?;
        self.auth_list().await
    }

    pub async fn auth_clear_secret(&self, id: &AuthId) -> Result<AuthConfigList, AppError> {
        if !domain::is_safe_auth_id(id.as_str()) {
            return Err(AppError::validation(
                "Invalid authentication id",
                vec![FieldIssue::new(
                    "authId",
                    "Invalid authentication identifier",
                )],
            ));
        }
        let config = self.inner.deps.workspace.load_auth_config(id).await?;
        match self
            .inner
            .deps
            .keychain
            .delete_secret(config.secret_ref().account())
        {
            Ok(()) | Err(domain::KeychainError::NotFound) => {}
            Err(error) => return Err(domain::keychain_error_to_app(error)),
        }
        self.auth_list().await
    }

    async fn auth_views(&self, configs: Vec<AuthConfig>) -> Result<AuthConfigList, AppError> {
        let mut views = Vec::with_capacity(configs.len());
        for config in configs {
            let secret_configured = self
                .inner
                .deps
                .keychain
                .get_secret(config.secret_ref().account())
                .is_ok();
            views.push(AuthConfigView {
                config,
                secret_configured,
            });
        }
        Ok(AuthConfigList {
            auth_configs: views,
        })
    }

    /// Best-effort cleanup after deleting an auth configuration. Failure never blocks the
    /// configuration deletion; leftover prefixes/accounts (never secret values) are recorded in
    /// the workspace cleanup ledger and retried on later auth operations.
    async fn cleanup_deleted_auth_secrets(&self, deleted: &AuthConfig) {
        let prefix = domain::auth_account_prefix(&deleted.id);
        let mut accounts = BTreeSet::new();
        accounts.insert(deleted.secret_ref().account().to_owned());
        let list_result = self.inner.deps.keychain.list_accounts();
        let list_failed = list_result.is_err();
        if let Ok(list) = list_result {
            for account in list {
                if account.starts_with(&prefix) {
                    accounts.insert(account);
                }
            }
        }
        let mut failed_accounts = Vec::new();
        for account in accounts {
            match self.inner.deps.keychain.delete_secret(&account) {
                Ok(()) | Err(domain::KeychainError::NotFound) => {}
                Err(_) => failed_accounts.push(account),
            }
        }
        if list_failed || !failed_accounts.is_empty() {
            let mut record = self
                .inner
                .deps
                .workspace
                .load_secret_cleanup()
                .await
                .unwrap_or_default();
            if !record.prefixes.iter().any(|item| item == &prefix) {
                record.prefixes.push(prefix);
            }
            for account in failed_accounts {
                if !record.accounts.iter().any(|item| item == &account) {
                    record.accounts.push(account);
                }
            }
            let _ = self.inner.deps.workspace.save_secret_cleanup(&record).await;
        }
    }

    async fn retry_pending_secret_cleanup(&self) -> Result<(), AppError> {
        let record = self.inner.deps.workspace.load_secret_cleanup().await?;
        if record.is_empty() {
            return Ok(());
        }
        let mut remaining = SecretCleanupRecord::default();
        let mut accounts: BTreeSet<String> = record.accounts.clone().into_iter().collect();
        for prefix in &record.prefixes {
            match self.inner.deps.keychain.list_accounts() {
                Ok(list) => {
                    for account in list {
                        if account.starts_with(prefix) {
                            accounts.insert(account);
                        }
                    }
                }
                Err(_) => {
                    if !remaining.prefixes.contains(prefix) {
                        remaining.prefixes.push(prefix.clone());
                    }
                }
            }
        }
        for account in accounts {
            match self.inner.deps.keychain.delete_secret(&account) {
                Ok(()) | Err(domain::KeychainError::NotFound) => {}
                Err(_) => {
                    if !remaining.accounts.contains(&account) {
                        remaining.accounts.push(account);
                    }
                }
            }
        }
        if remaining != record {
            self.inner
                .deps
                .workspace
                .save_secret_cleanup(&remaining)
                .await?;
        }
        Ok(())
    }

    /// Validates and snapshots synchronously, registers cancellation, then returns immediately.
    pub async fn request_execute(
        &self,
        mut draft: RequestDraft,
        sink: Arc<dyn EventSink>,
    ) -> Result<ExecutionId, AppError> {
        let execution_id = ExecutionId(self.inner.deps.ids.next_id("exec"));
        let created_at = self.inner.deps.clock.now();
        let variables = self
            .inner
            .deps
            .workspace
            .active_environment_variables()
            .await?;
        draft.auth_ref = match domain::normalize_auth_ref(draft.auth_ref.take()) {
            Ok(normalized) => normalized.map(|id| id.as_str().to_owned()),
            Err(issue) => {
                return Err(AppError::validation(
                    "Request validation failed",
                    vec![issue],
                ))
            }
        };
        let auth_config = match &draft.auth_ref {
            Some(id) => Some(
                self.inner
                    .deps
                    .workspace
                    .load_auth_config(&AuthId(id.clone()))
                    .await?,
            ),
            None => None,
        };
        let snapshot = prepare_snapshot(
            &draft,
            execution_id.clone(),
            created_at,
            &variables,
            auth_config.as_ref().map(|config| ExecutionAuth {
                config,
                keychain: self.inner.deps.keychain.as_ref(),
            }),
            self.inner.deps.keychain.as_ref(),
        )?;
        let (flag, receiver) = CancelFlag::pair();
        {
            let mut registry = self.inner.registry.lock().await;
            registry.entries.insert(
                execution_id.as_str().to_owned(),
                ActiveExecution {
                    cancel: flag,
                    state: ActiveState::Running,
                    blob_ref: None,
                },
            );
        }
        let application = self.clone();
        tokio::spawn(async move {
            application.run_execution(snapshot, sink, receiver).await;
        });
        Ok(execution_id)
    }

    pub async fn request_cancel(
        &self,
        execution_id: &ExecutionId,
    ) -> Result<CancelResult, AppError> {
        if !domain::is_safe_local_id(execution_id.as_str()) {
            return Err(AppError::validation(
                "Invalid execution id",
                vec![FieldIssue::new(
                    "executionId",
                    "Invalid execution identifier",
                )],
            ));
        }
        {
            let mut registry = self.inner.registry.lock().await;
            if let Some(entry) = registry.entries.get_mut(execution_id.as_str()) {
                let outcome = match entry.state {
                    ActiveState::Running => {
                        entry.state = ActiveState::Cancelling;
                        entry.cancel.cancel();
                        CancelOutcomeKind::Requested
                    }
                    ActiveState::Cancelling => CancelOutcomeKind::AlreadyRequested,
                    ActiveState::Finished => CancelOutcomeKind::AlreadyFinished,
                };
                return Ok(CancelResult {
                    execution_id: execution_id.clone(),
                    outcome,
                });
            }
        }
        match self.inner.deps.history.get(execution_id).await? {
            Some(_) => Ok(CancelResult {
                execution_id: execution_id.clone(),
                outcome: CancelOutcomeKind::AlreadyFinished,
            }),
            None => Err(AppError::new(
                error_codes::EXECUTION_NOT_FOUND,
                "Execution was not found",
                false,
            )),
        }
    }

    pub async fn execution_read_body(
        &self,
        execution_id: &ExecutionId,
        offset: u64,
        length: u64,
    ) -> Result<BodySlice, AppError> {
        if !domain::is_safe_local_id(execution_id.as_str())
            || !execution_id.as_str().starts_with("exec-")
        {
            return Err(AppError::validation(
                "Invalid execution id",
                vec![FieldIssue::new(
                    "executionId",
                    "Invalid execution identifier",
                )],
            ));
        }
        if length == 0 || length > limits::BODY_PAGE_MAX_BYTES {
            return Err(AppError::validation(
                "Invalid body page length",
                vec![FieldIssue::new(
                    "length",
                    format!(
                        "length must be between 1 and {}",
                        limits::BODY_PAGE_MAX_BYTES
                    ),
                )],
            ));
        }

        let active_blob = {
            let registry = self.inner.registry.lock().await;
            registry
                .entries
                .get(execution_id.as_str())
                .map(|entry| entry.blob_ref.clone())
        };
        let blob_ref = match active_blob {
            Some(Some(blob_ref)) => blob_ref,
            Some(None) => {
                return Err(AppError::new(
                    error_codes::BODY_NOT_AVAILABLE,
                    "Response body is not available yet",
                    true,
                ));
            }
            None => match self.inner.deps.history.get(execution_id).await? {
                Some(record) => match record.blob_ref {
                    Some(blob_ref) => blob_ref,
                    None => {
                        return Err(AppError::new(
                            error_codes::BODY_NOT_AVAILABLE,
                            "Execution has no persisted body",
                            false,
                        ));
                    }
                },
                None => {
                    return Err(AppError::new(
                        error_codes::EXECUTION_NOT_FOUND,
                        "Execution was not found",
                        false,
                    ));
                }
            },
        };

        let total = match self.inner.deps.blobs.size(&blob_ref).await? {
            Some(size) => size,
            None => {
                return Err(AppError::new(
                    error_codes::BODY_NOT_AVAILABLE,
                    "Response body is not available",
                    false,
                ));
            }
        };
        if offset > total {
            return Err(AppError::new(
                error_codes::RANGE_OUT_OF_BOUNDS,
                "Requested offset is beyond the response body",
                false,
            )
            .with_detail("totalBytes", total.to_string()));
        }
        let available = total - offset;
        let to_read = length.min(available);
        let data = if to_read == 0 {
            Vec::new()
        } else {
            match self
                .inner
                .deps
                .blobs
                .read_range(&blob_ref, offset, to_read)
                .await?
            {
                Some(data) => data,
                None => {
                    return Err(AppError::new(
                        error_codes::BODY_NOT_AVAILABLE,
                        "Response body is not available",
                        false,
                    ));
                }
            }
        };
        let returned = data.len() as u64;
        let eof = offset.saturating_add(returned) >= total;
        let utf8_valid = std::str::from_utf8(&data).is_ok();
        Ok(BodySlice {
            execution_id: execution_id.clone(),
            offset,
            data,
            total_bytes: total,
            eof,
            utf8_valid,
        })
    }

    pub async fn history_list(
        &self,
        cursor: Option<String>,
        limit: Option<u32>,
    ) -> Result<HistoryPage, AppError> {
        let limit = limit.unwrap_or(limits::DEFAULT_HISTORY_PAGE_SIZE);
        if limit == 0 || limit > limits::MAX_HISTORY_PAGE_SIZE {
            return Err(AppError::validation(
                "History page size is out of range",
                vec![FieldIssue::new(
                    "limit",
                    format!(
                        "limit must be between 1 and {}",
                        limits::MAX_HISTORY_PAGE_SIZE
                    ),
                )],
            ));
        }
        self.inner.deps.history.list(cursor.as_deref(), limit).await
    }

    async fn run_execution(
        &self,
        snapshot: ExecutionSnapshot,
        sink: Arc<dyn EventSink>,
        cancel_receiver: watch::Receiver<bool>,
    ) {
        let start = Instant::now();
        let deadline = start + snapshot.timeout();
        let mut emitter = Emitter {
            sink,
            clock: self.inner.deps.clock.clone(),
            execution_id: snapshot.execution_id().clone(),
            sequence: 0,
        };
        emitter.emit(ExecutionEventKind::Started);
        // Pre-hook is reserved and disabled: script text is never interpreted or executed.
        debug_assert!(!snapshot.pre_hook().enabled());

        let transport_request = TransportRequest {
            method: snapshot.method().to_owned(),
            url: snapshot.url().to_owned(),
            headers: snapshot
                .headers()
                .iter()
                .map(|header| (header.key.clone(), header.value.clone()))
                .collect(),
            body: snapshot.body().map(<[u8]>::to_vec),
        };

        let response = {
            let send = self.inner.deps.transport.send(transport_request);
            tokio::pin!(send);
            tokio::select! {
                biased;
                _ = wait_cancel(cancel_receiver.clone()) => {
                    let outcome = RunOutcome::cancelled(elapsed_ms(start), None, 0, None, false, false);
                    self.finish_execution(&snapshot, &mut emitter, outcome).await;
                    return;
                }
                _ = tokio::time::sleep_until(deadline) => {
                    let error = AppError::new(error_codes::TIMEOUT, "Request timed out", true);
                    let outcome = RunOutcome::failed(elapsed_ms(start), None, 0, None, false, false, error);
                    self.finish_execution(&snapshot, &mut emitter, outcome).await;
                    return;
                }
                result = &mut send => match result {
                    Ok(response) => response,
                    Err(error) => {
                        let app_error = AppError::new(error.code, error.message, error.retryable);
                        let outcome = RunOutcome::failed(
                            elapsed_ms(start), None, 0, None, false, false, app_error,
                        );
                        self.finish_execution(&snapshot, &mut emitter, outcome).await;
                        return;
                    }
                }
            }
        };

        let status_code = response.status;
        let response_headers: Vec<KeyValue> = response
            .headers
            .iter()
            .map(|(key, value)| KeyValue::enabled(key.clone(), value.clone()))
            .collect();
        emitter.emit(ExecutionEventKind::ResponseMetadata {
            status_code,
            headers: response_headers,
        });

        let mut blob = match self
            .inner
            .deps
            .blobs
            .create_blob(snapshot.execution_id())
            .await
        {
            Ok((blob_ref, writer)) => {
                let mut registry = self.inner.registry.lock().await;
                if let Some(entry) = registry.entries.get_mut(snapshot.execution_id().as_str()) {
                    entry.blob_ref = Some(blob_ref.clone());
                }
                BlobHandle {
                    writer,
                    blob_ref,
                    size: 0,
                }
            }
            Err(_) => {
                let error = AppError::storage("Failed to create response body storage");
                let outcome = RunOutcome::failed(
                    elapsed_ms(start),
                    Some(status_code),
                    0,
                    None,
                    false,
                    false,
                    error,
                );
                self.finish_execution(&snapshot, &mut emitter, outcome)
                    .await;
                return;
            }
        };

        let mut preview =
            PreviewState::new(limits::PREVIEW_LIMIT_BYTES, limits::PREVIEW_EVENT_MAX_BYTES);
        let mut last_progress_bytes: u64 = 0;
        let mut last_progress_at = Instant::now();
        let mut body_stream = response.body;
        let mut stop = loop {
            let next = tokio::select! {
                biased;
                _ = wait_cancel(cancel_receiver.clone()) => {
                    break LoopStop::Cancelled;
                }
                _ = tokio::time::sleep_until(deadline) => {
                    break LoopStop::Timeout;
                }
                item = body_stream.next() => item,
            };
            match next {
                None => break LoopStop::Completed,
                Some(Ok(chunk)) => {
                    if chunk.is_empty() {
                        continue;
                    }
                    if blob.writer.write_chunk(&chunk).await.is_err() {
                        break LoopStop::StorageError;
                    }
                    blob.size = blob.size.saturating_add(chunk.len() as u64);
                    for update in preview.push_chunk(&chunk) {
                        emitter.emit(ExecutionEventKind::Preview {
                            text: update.text,
                            truncated: update.truncated,
                            invalid_utf8: update.invalid_utf8,
                        });
                    }
                    let now = Instant::now();
                    let elapsed_since_progress =
                        u64::try_from(now.duration_since(last_progress_at).as_millis())
                            .unwrap_or(u64::MAX);
                    if blob.size.saturating_sub(last_progress_bytes) >= limits::PROGRESS_STEP_BYTES
                        || elapsed_since_progress >= limits::PROGRESS_INTERVAL_MS
                    {
                        emitter.emit(ExecutionEventKind::Progress {
                            received_bytes: blob.size,
                        });
                        last_progress_bytes = blob.size;
                        last_progress_at = now;
                    }
                }
                Some(Err(error)) => break LoopStop::TransportError(error),
            }
        };

        let preview_updates = if matches!(stop, LoopStop::Cancelled) {
            preview.abandon_pending()
        } else {
            preview.finish()
        };
        for update in preview_updates {
            emitter.emit(ExecutionEventKind::Preview {
                text: update.text,
                truncated: update.truncated,
                invalid_utf8: update.invalid_utf8,
            });
        }

        let blob_finish_failed = blob.writer.finish().await.is_err();
        if blob_finish_failed {
            // Any storage-stage failure (including finish on an otherwise cancelled/timeout
            // stream) is terminal `failed`/`STORAGE_ERROR`; it must never be reported as
            // completed/cancelled with an unreadable blob reference.
            stop = LoopStop::StorageError;
        }
        // Post-hook is reserved and disabled: no script execution after the stream.
        debug_assert!(!snapshot.post_hook().enabled());

        let duration_ms = elapsed_ms(start);
        let preview_truncated = preview.truncated();
        let preview_invalid_utf8 = preview.invalid_utf8();
        let outcome = if matches!(stop, LoopStop::StorageError) {
            // Discard the half-product blob and clear any active reference so no consumer can
            // observe a dangling or partial blob after a storage failure.
            {
                let mut registry = self.inner.registry.lock().await;
                if let Some(entry) = registry.entries.get_mut(snapshot.execution_id().as_str()) {
                    entry.blob_ref = None;
                }
            }
            let BlobHandle {
                writer,
                blob_ref,
                size: _,
            } = blob;
            drop(writer);
            let _ = self.inner.deps.blobs.remove(&blob_ref).await;
            let error = AppError::storage("Failed to persist response body");
            RunOutcome::failed(
                duration_ms,
                Some(status_code),
                0,
                None,
                preview_truncated,
                preview_invalid_utf8,
                error,
            )
        } else {
            let body_size_bytes = blob.size;
            let blob_ref = Some(blob.blob_ref.clone());
            match stop {
                LoopStop::Completed => {
                    let status = if (200..300).contains(&status_code) {
                        ExecutionStatus::Success
                    } else {
                        ExecutionStatus::HttpError
                    };
                    RunOutcome::completed(
                        status,
                        Some(status_code),
                        duration_ms,
                        body_size_bytes,
                        blob_ref,
                        preview_truncated,
                        preview_invalid_utf8,
                    )
                }
                LoopStop::Cancelled => RunOutcome::cancelled(
                    duration_ms,
                    Some(status_code),
                    body_size_bytes,
                    blob_ref,
                    preview_truncated,
                    preview_invalid_utf8,
                ),
                LoopStop::Timeout => {
                    let error = AppError::new(error_codes::TIMEOUT, "Request timed out", true);
                    RunOutcome::failed(
                        duration_ms,
                        Some(status_code),
                        body_size_bytes,
                        blob_ref,
                        preview_truncated,
                        preview_invalid_utf8,
                        error,
                    )
                }
                LoopStop::TransportError(error) => {
                    let app_error = AppError::new(error.code, error.message, error.retryable);
                    RunOutcome::failed(
                        duration_ms,
                        Some(status_code),
                        body_size_bytes,
                        blob_ref,
                        preview_truncated,
                        preview_invalid_utf8,
                        app_error,
                    )
                }
                LoopStop::StorageError => unreachable!("storage failure handled above"),
            }
        };
        self.finish_execution(&snapshot, &mut emitter, outcome)
            .await;
    }

    async fn finish_execution(
        &self,
        snapshot: &ExecutionSnapshot,
        emitter: &mut Emitter,
        outcome: RunOutcome,
    ) {
        let execution_id = snapshot.execution_id();
        {
            let mut registry = self.inner.registry.lock().await;
            if let Some(entry) = registry.entries.get_mut(execution_id.as_str()) {
                entry.state = ActiveState::Finished;
                entry.blob_ref = outcome.blob_ref.clone();
            }
        }

        let digest = domain::request_digest_with_redactions(
            snapshot.method(),
            snapshot.url(),
            snapshot.headers(),
            snapshot.sensitive_header_names(),
            snapshot.sensitive_query_names(),
            snapshot.sensitive_values(),
        );
        let record = ExecutionRecord {
            execution_id: execution_id.clone(),
            request_id: snapshot.request_id().cloned(),
            request: digest,
            status: outcome.status,
            http_status: outcome.http_status,
            error_code: outcome.error_code.clone(),
            error_message: outcome.error_message.clone(),
            started_at: snapshot.created_at(),
            finished_at: self.inner.deps.clock.now(),
            duration_ms: outcome.duration_ms,
            body_size_bytes: outcome.body_size_bytes,
            blob_ref: outcome.blob_ref.clone(),
            preview_truncated: outcome.preview_truncated,
        };

        let history_result = self.inner.deps.history.insert(record).await;
        let terminal_kind = match history_result {
            Ok(()) => outcome.into_event_kind(),
            Err(_) => ExecutionEventKind::Failed {
                // No durable history row (and therefore no readable body) exists: the terminal
                // event must not claim a persisted body size. The completed blob is left for
                // startup orphan cleanup (B2).
                error: AppError::storage("Failed to persist execution metadata"),
                duration_ms: outcome.duration_ms,
                body_size_bytes: 0,
                http_status: outcome.http_status,
                preview_truncated: outcome.preview_truncated,
                preview_invalid_utf8: outcome.preview_invalid_utf8,
            },
        };
        emitter.emit(terminal_kind);
        self.inner
            .registry
            .lock()
            .await
            .entries
            .remove(execution_id.as_str());
    }
}

struct Emitter {
    sink: Arc<dyn EventSink>,
    clock: Arc<dyn Clock>,
    execution_id: ExecutionId,
    sequence: u64,
}

impl Emitter {
    fn emit(&mut self, kind: ExecutionEventKind) {
        self.sequence += 1;
        let event = ExecutionEvent {
            envelope: domain::EventEnvelope {
                execution_id: self.execution_id.clone(),
                sequence: self.sequence,
                timestamp: self.clock.now(),
            },
            kind,
        };
        self.sink.emit(event);
    }
}

struct BlobHandle {
    writer: Box<dyn BlobWriter>,
    blob_ref: String,
    size: u64,
}

enum LoopStop {
    Completed,
    Cancelled,
    Timeout,
    TransportError(TransportError),
    StorageError,
}

enum TerminalData {
    Completed { status_code: u16 },
    Failed { error: AppError },
    Cancelled,
}

struct RunOutcome {
    status: ExecutionStatus,
    http_status: Option<u16>,
    error_code: Option<String>,
    error_message: Option<String>,
    duration_ms: u64,
    body_size_bytes: u64,
    blob_ref: Option<String>,
    preview_truncated: bool,
    preview_invalid_utf8: bool,
    terminal: TerminalData,
}

impl RunOutcome {
    #[allow(clippy::too_many_arguments)]
    fn completed(
        status: ExecutionStatus,
        http_status: Option<u16>,
        duration_ms: u64,
        body_size_bytes: u64,
        blob_ref: Option<String>,
        preview_truncated: bool,
        preview_invalid_utf8: bool,
    ) -> Self {
        Self {
            status,
            http_status,
            error_code: None,
            error_message: None,
            duration_ms,
            body_size_bytes,
            blob_ref,
            preview_truncated,
            preview_invalid_utf8,
            terminal: TerminalData::Completed {
                status_code: http_status.unwrap_or(0),
            },
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn failed(
        duration_ms: u64,
        http_status: Option<u16>,
        body_size_bytes: u64,
        blob_ref: Option<String>,
        preview_truncated: bool,
        preview_invalid_utf8: bool,
        error: AppError,
    ) -> Self {
        Self {
            status: ExecutionStatus::TransportFailed,
            http_status,
            error_code: Some(error.code.clone()),
            error_message: Some(error.message.clone()),
            duration_ms,
            body_size_bytes,
            blob_ref,
            preview_truncated,
            preview_invalid_utf8,
            terminal: TerminalData::Failed { error },
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn cancelled(
        duration_ms: u64,
        http_status: Option<u16>,
        body_size_bytes: u64,
        blob_ref: Option<String>,
        preview_truncated: bool,
        preview_invalid_utf8: bool,
    ) -> Self {
        Self {
            status: ExecutionStatus::Cancelled,
            http_status,
            error_code: Some(error_codes::CANCELLED.to_owned()),
            error_message: Some("Execution cancelled".to_owned()),
            duration_ms,
            body_size_bytes,
            blob_ref,
            preview_truncated,
            preview_invalid_utf8,
            terminal: TerminalData::Cancelled,
        }
    }

    fn into_event_kind(self) -> ExecutionEventKind {
        match self.terminal {
            TerminalData::Completed { status_code } => ExecutionEventKind::Completed {
                status_code,
                duration_ms: self.duration_ms,
                body_size_bytes: self.body_size_bytes,
                preview_truncated: self.preview_truncated,
                preview_invalid_utf8: self.preview_invalid_utf8,
            },
            TerminalData::Failed { error } => ExecutionEventKind::Failed {
                error,
                duration_ms: self.duration_ms,
                body_size_bytes: self.body_size_bytes,
                http_status: self.http_status,
                preview_truncated: self.preview_truncated,
                preview_invalid_utf8: self.preview_invalid_utf8,
            },
            TerminalData::Cancelled => ExecutionEventKind::Cancelled {
                duration_ms: self.duration_ms,
                body_size_bytes: self.body_size_bytes,
                http_status: self.http_status,
                preview_truncated: self.preview_truncated,
                preview_invalid_utf8: self.preview_invalid_utf8,
            },
        }
    }
}

fn elapsed_ms(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FixedClock;

    impl Clock for FixedClock {
        fn now(&self) -> Timestamp {
            Timestamp::parse_rfc3339("2026-12-21T00:00:00Z").unwrap()
        }
    }

    #[test]
    fn health_uses_injected_clock_not_desktop_host() {
        let health = health(&FixedClock);
        assert_eq!(health.timestamp.to_rfc3339(), "2026-12-21T00:00:00Z");
    }
}
