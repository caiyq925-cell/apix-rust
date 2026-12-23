//! Git-friendly YAML workspace storage. YAML files are the single source of truth for
//! collections and requests; writes are atomic and guarded by optimistic revisions.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use apix_core::domain::limits::WORKSPACE_FORMAT_VERSION;
use apix_core::domain::{
    build_auth_config, collection_request_ids, count_collection_nodes, error_codes, find_folder,
    is_safe_auth_id, is_safe_collection_id, is_safe_environment_id, is_safe_example_id,
    is_safe_folder_id, is_safe_local_id, is_safe_revision, is_safe_secret_account,
    normalize_collection_name, normalize_example_name, normalize_folder_name, normalize_method,
    normalize_request_name, parent_folder_depth, redact_saved_response_headers,
    secret_account_prefix_is_valid, subtree_folder_height, tree_contains_request,
    validate_auth_config, validate_auth_config_create, validate_auth_config_draft,
    validate_collection_tree, validate_environment_content, validate_environment_draft,
    validate_environment_variable_refs, validate_new_environment,
    validate_request_extension_fields, validate_saved_example_request_storage,
    validate_saved_example_response, ApiKeyLocation, AppError, AuthConfig, AuthConfigCreate,
    AuthConfigDraft, AuthId, AuthParams, AuthType, BodyKind, Collection, CollectionNode,
    Environment, EnvironmentDraft, EnvironmentId, EnvironmentList, EnvironmentVariable,
    EnvironmentVariableKind, FieldIssue, KeyValue, MultipartField, MultipartFieldKind,
    RequestDefinition, RequestDraft, RequestHooks, RequestId, RequestPlacement, SavedExample,
    SavedExampleDraft, SavedExampleList, SavedExampleRequest, SavedExampleResponse,
    SavedExampleSummary, SavedResponseHeader, SecretCleanupRecord, SecretRef, WorkspaceView,
    DEFAULT_ENVIRONMENT_ID,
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
const TX_CREATE_ENVIRONMENT: &str = "createEnvironment";
const TX_DELETE_ENVIRONMENT: &str = "deleteEnvironment";
const TX_CREATE_AUTH_CONFIG: &str = "createAuthConfig";
const TX_DELETE_AUTH_CONFIG: &str = "deleteAuthConfig";
const TX_CREATE_COLLECTION: &str = "createCollection";
const TX_DELETE_COLLECTION: &str = "deleteCollection";
const TX_DELETE_REQUEST: &str = "deleteRequest";
const CLEANUP_RECORD_VERSION: u32 = 1;

/// A recovery record is written atomically before a multi-file mutation starts. Its presence
/// tells the next `open`/`save` how to deterministically finish or roll back the mutation.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PendingTransaction {
    version: u32,
    kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    request_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    collection_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    workspace_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    environment_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    auth_id: Option<String>,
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
    CreateEnvironment {
        environment_id: String,
    },
    DeleteEnvironment {
        environment_id: String,
    },
    CreateAuthConfig {
        auth_id: String,
    },
    DeleteAuthConfig {
        auth_id: String,
    },
    CreateCollection {
        collection_id: String,
    },
    DeleteCollection {
        collection_id: String,
    },
    DeleteRequest {
        collection_id: String,
        request_id: String,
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
            request_id: Some(request_id.to_owned()),
            collection_id: Some(collection_id.to_owned()),
            workspace_id: None,
            environment_id: None,
            auth_id: None,
        }
    }

    fn init_workspace(request_id: &str, workspace_id: &str) -> Self {
        Self {
            version: RECOVERY_VERSION,
            kind: TX_INIT_WORKSPACE.to_owned(),
            request_id: Some(request_id.to_owned()),
            collection_id: None,
            workspace_id: Some(workspace_id.to_owned()),
            environment_id: None,
            auth_id: None,
        }
    }

    fn create_environment(environment_id: &str) -> Self {
        Self {
            version: RECOVERY_VERSION,
            kind: TX_CREATE_ENVIRONMENT.to_owned(),
            request_id: None,
            collection_id: None,
            workspace_id: None,
            environment_id: Some(environment_id.to_owned()),
            auth_id: None,
        }
    }

    fn delete_environment(environment_id: &str) -> Self {
        Self {
            version: RECOVERY_VERSION,
            kind: TX_DELETE_ENVIRONMENT.to_owned(),
            request_id: None,
            collection_id: None,
            workspace_id: None,
            environment_id: Some(environment_id.to_owned()),
            auth_id: None,
        }
    }

    fn create_auth_config(auth_id: &str) -> Self {
        Self {
            version: RECOVERY_VERSION,
            kind: TX_CREATE_AUTH_CONFIG.to_owned(),
            request_id: None,
            collection_id: None,
            workspace_id: None,
            environment_id: None,
            auth_id: Some(auth_id.to_owned()),
        }
    }

    fn delete_auth_config(auth_id: &str) -> Self {
        Self {
            version: RECOVERY_VERSION,
            kind: TX_DELETE_AUTH_CONFIG.to_owned(),
            request_id: None,
            collection_id: None,
            workspace_id: None,
            environment_id: None,
            auth_id: Some(auth_id.to_owned()),
        }
    }

    fn create_collection(collection_id: &str) -> Self {
        Self {
            version: RECOVERY_VERSION,
            kind: TX_CREATE_COLLECTION.to_owned(),
            request_id: None,
            collection_id: Some(collection_id.to_owned()),
            workspace_id: None,
            environment_id: None,
            auth_id: None,
        }
    }

    fn delete_collection(collection_id: &str) -> Self {
        Self {
            version: RECOVERY_VERSION,
            kind: TX_DELETE_COLLECTION.to_owned(),
            request_id: None,
            collection_id: Some(collection_id.to_owned()),
            workspace_id: None,
            environment_id: None,
            auth_id: None,
        }
    }

    fn delete_request(collection_id: &str, request_id: &str) -> Self {
        Self {
            version: RECOVERY_VERSION,
            kind: TX_DELETE_REQUEST.to_owned(),
            request_id: Some(request_id.to_owned()),
            collection_id: Some(collection_id.to_owned()),
            workspace_id: None,
            environment_id: None,
            auth_id: None,
        }
    }

    fn validate(self) -> Result<PendingTx, AppError> {
        if self.version != RECOVERY_VERSION {
            return Err(invalid_recovery_record());
        }
        match self.kind.as_str() {
            TX_CREATE_REQUEST => {
                let request_id = self.request_id.ok_or_else(invalid_recovery_record)?;
                let collection_id = self.collection_id.ok_or_else(invalid_recovery_record)?;
                if self.workspace_id.is_some()
                    || self.environment_id.is_some()
                    || self.auth_id.is_some()
                    || !is_safe_local_id(&collection_id)
                    || !is_safe_local_id(&request_id)
                    || !request_id.starts_with("req-")
                {
                    return Err(invalid_recovery_record());
                }
                Ok(PendingTx::CreateRequest {
                    collection_id,
                    request_id,
                })
            }
            TX_INIT_WORKSPACE => {
                let request_id = self.request_id.ok_or_else(invalid_recovery_record)?;
                let workspace_id = self.workspace_id.ok_or_else(invalid_recovery_record)?;
                if self.collection_id.is_some()
                    || self.environment_id.is_some()
                    || self.auth_id.is_some()
                    || !is_safe_local_id(&request_id)
                    || !request_id.starts_with("req-")
                    || !is_safe_local_id(&workspace_id)
                    || !workspace_id.starts_with("ws-")
                {
                    return Err(invalid_recovery_record());
                }
                Ok(PendingTx::InitWorkspace {
                    request_id,
                    workspace_id,
                })
            }
            TX_CREATE_ENVIRONMENT | TX_DELETE_ENVIRONMENT => {
                let environment_id = self.environment_id.ok_or_else(invalid_recovery_record)?;
                if self.request_id.is_some()
                    || self.collection_id.is_some()
                    || self.workspace_id.is_some()
                    || self.auth_id.is_some()
                    || !is_safe_environment_id(&environment_id)
                {
                    return Err(invalid_recovery_record());
                }
                if self.kind == TX_CREATE_ENVIRONMENT {
                    Ok(PendingTx::CreateEnvironment { environment_id })
                } else {
                    Ok(PendingTx::DeleteEnvironment { environment_id })
                }
            }
            TX_CREATE_AUTH_CONFIG | TX_DELETE_AUTH_CONFIG => {
                let auth_id = self.auth_id.ok_or_else(invalid_recovery_record)?;
                if self.request_id.is_some()
                    || self.collection_id.is_some()
                    || self.workspace_id.is_some()
                    || self.environment_id.is_some()
                    || !is_safe_auth_id(&auth_id)
                {
                    return Err(invalid_recovery_record());
                }
                if self.kind == TX_CREATE_AUTH_CONFIG {
                    Ok(PendingTx::CreateAuthConfig { auth_id })
                } else {
                    Ok(PendingTx::DeleteAuthConfig { auth_id })
                }
            }
            TX_CREATE_COLLECTION | TX_DELETE_COLLECTION => {
                let collection_id = self.collection_id.ok_or_else(invalid_recovery_record)?;
                if self.request_id.is_some()
                    || self.workspace_id.is_some()
                    || self.environment_id.is_some()
                    || self.auth_id.is_some()
                    || !is_safe_collection_id(&collection_id)
                {
                    return Err(invalid_recovery_record());
                }
                if self.kind == TX_CREATE_COLLECTION {
                    Ok(PendingTx::CreateCollection { collection_id })
                } else {
                    Ok(PendingTx::DeleteCollection { collection_id })
                }
            }
            TX_DELETE_REQUEST => {
                let request_id = self.request_id.ok_or_else(invalid_recovery_record)?;
                let collection_id = self.collection_id.ok_or_else(invalid_recovery_record)?;
                if self.workspace_id.is_some()
                    || self.environment_id.is_some()
                    || self.auth_id.is_some()
                    || !is_safe_collection_id(&collection_id)
                    || !is_safe_local_id(&request_id)
                    || !request_id.starts_with("req-")
                {
                    return Err(invalid_recovery_record());
                }
                Ok(PendingTx::DeleteRequest {
                    collection_id,
                    request_id,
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

#[derive(Debug, Clone)]
struct WorkspaceFile {
    format_version: u32,
    id: String,
    name: String,
    collections: Vec<String>,
    environments: Vec<String>,
    active_environment: Option<String>,
    /// False only for legacy `apix.yaml` files that predate environment fields.
    environments_field_present: bool,
    auth_configs: Vec<String>,
    /// False for workspaces that do not yet declare the optional authConfigs field.
    auth_configs_field_present: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceFileRead {
    format_version: u32,
    id: String,
    name: String,
    collections: Vec<String>,
    #[serde(default)]
    environments: Option<Vec<String>>,
    #[serde(default)]
    active_environment: Option<String>,
    #[serde(default)]
    auth_configs: Option<Vec<String>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceFileWrite<'a> {
    format_version: u32,
    id: &'a str,
    name: &'a str,
    collections: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    environments: Option<&'a [String]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    active_environment: Option<Option<&'a str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    auth_configs: Option<&'a [String]>,
}

impl WorkspaceFile {
    fn to_write(&self) -> WorkspaceFileWrite<'_> {
        WorkspaceFileWrite {
            format_version: self.format_version,
            id: &self.id,
            name: &self.name,
            collections: &self.collections,
            environments: self
                .environments_field_present
                .then_some(self.environments.as_slice()),
            active_environment: self
                .environments_field_present
                .then_some(self.active_environment.as_deref()),
            auth_configs: self
                .auth_configs_field_present
                .then_some(self.auth_configs.as_slice()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum EnvironmentVariableKindFile {
    Plain,
    Secret,
}

/// Stored environment variable row. Legacy files omit `valueKind`/`secretRef` and default to
/// plain. Secret rows serialize `{key, enabled, valueKind: secret, secretRef}` and never `value`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EnvironmentVariableFile {
    key: String,
    enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    value_kind: Option<EnvironmentVariableKindFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    secret_ref: Option<String>,
}

impl EnvironmentVariableFile {
    fn into_variable(self) -> Result<EnvironmentVariable, AppError> {
        let kind = self
            .value_kind
            .unwrap_or(EnvironmentVariableKindFile::Plain);
        match kind {
            EnvironmentVariableKindFile::Plain => {
                if self.secret_ref.is_some() {
                    return Err(AppError::storage("Stored environment is invalid"));
                }
                let value = self
                    .value
                    .ok_or_else(|| AppError::storage("Stored environment is invalid"))?;
                Ok(EnvironmentVariable {
                    key: self.key,
                    enabled: self.enabled,
                    value_kind: EnvironmentVariableKind::Plain,
                    value: Some(value),
                    secret_ref: None,
                })
            }
            EnvironmentVariableKindFile::Secret => {
                if self.value.is_some() {
                    return Err(AppError::storage("Stored environment is invalid"));
                }
                let raw_ref = self
                    .secret_ref
                    .ok_or_else(|| AppError::storage("Stored environment is invalid"))?;
                let secret_ref = SecretRef::parse(&raw_ref)
                    .map_err(|_| AppError::storage("Stored environment is invalid"))?;
                Ok(EnvironmentVariable {
                    key: self.key,
                    enabled: self.enabled,
                    value_kind: EnvironmentVariableKind::Secret,
                    value: None,
                    secret_ref: Some(secret_ref),
                })
            }
        }
    }

    fn from_variable(variable: &EnvironmentVariable) -> Self {
        match variable.value_kind {
            EnvironmentVariableKind::Plain => Self {
                key: variable.key.clone(),
                enabled: variable.enabled,
                value: variable.value.clone(),
                value_kind: None,
                secret_ref: None,
            },
            EnvironmentVariableKind::Secret => Self {
                key: variable.key.clone(),
                enabled: variable.enabled,
                value: None,
                value_kind: Some(EnvironmentVariableKindFile::Secret),
                secret_ref: variable.secret_ref.as_ref().map(SecretRef::to_uri),
            },
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EnvironmentFile {
    format_version: u32,
    id: String,
    revision: String,
    name: String,
    #[serde(default)]
    variables: Vec<EnvironmentVariableFile>,
}

impl EnvironmentFile {
    fn into_environment(self) -> Result<Environment, AppError> {
        if self.format_version != WORKSPACE_FORMAT_VERSION {
            return Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "Environment file formatVersion is not supported",
                false,
            ));
        }
        if !is_safe_environment_id(&self.id) {
            return Err(AppError::storage("Stored environment has an invalid id"));
        }
        if self.revision.is_empty() {
            return Err(AppError::storage(
                "Stored environment has an empty revision",
            ));
        }
        let mut variables = Vec::with_capacity(self.variables.len());
        for variable in self.variables {
            variables.push(variable.into_variable()?);
        }
        let env_id = EnvironmentId(self.id);
        if !validate_environment_content(&self.name, &variables).is_empty()
            || !validate_environment_variable_refs(&env_id, &variables).is_empty()
        {
            return Err(AppError::storage("Stored environment is invalid"));
        }
        Ok(Environment {
            id: env_id,
            name: self.name,
            revision: self.revision,
            variables,
        })
    }

    fn from_environment(environment: &Environment) -> Self {
        Self {
            format_version: WORKSPACE_FORMAT_VERSION,
            id: environment.id.0.clone(),
            revision: environment.revision.clone(),
            name: environment.name.clone(),
            variables: environment
                .variables
                .iter()
                .map(EnvironmentVariableFile::from_variable)
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum AuthTypeFile {
    Bearer,
    Basic,
    ApiKey,
}

impl From<AuthType> for AuthTypeFile {
    fn from(value: AuthType) -> Self {
        match value {
            AuthType::Bearer => Self::Bearer,
            AuthType::Basic => Self::Basic,
            AuthType::ApiKey => Self::ApiKey,
        }
    }
}

impl From<AuthTypeFile> for AuthType {
    fn from(value: AuthTypeFile) -> Self {
        match value {
            AuthTypeFile::Bearer => Self::Bearer,
            AuthTypeFile::Basic => Self::Basic,
            AuthTypeFile::ApiKey => Self::ApiKey,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum ApiKeyLocationFile {
    Header,
    Query,
}

impl From<ApiKeyLocation> for ApiKeyLocationFile {
    fn from(value: ApiKeyLocation) -> Self {
        match value {
            ApiKeyLocation::Header => Self::Header,
            ApiKeyLocation::Query => Self::Query,
        }
    }
}

impl From<ApiKeyLocationFile> for ApiKeyLocation {
    fn from(value: ApiKeyLocationFile) -> Self {
        match value {
            ApiKeyLocationFile::Header => Self::Header,
            ApiKeyLocationFile::Query => Self::Query,
        }
    }
}

/// Persisted authentication configuration. Only SecretRef URIs appear here; plaintext secret
/// values are never written to YAML (unknown fields such as `token`/`password` are rejected).
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AuthConfigFile {
    format_version: u32,
    id: String,
    revision: String,
    name: String,
    #[serde(rename = "type")]
    auth_type: AuthTypeFile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    token_secret_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    password_secret_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    api_key_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    api_key_location: Option<ApiKeyLocationFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    api_key_value_secret_ref: Option<String>,
}

fn invalid_stored_auth() -> AppError {
    AppError::storage("Stored authentication configuration is invalid")
}

impl AuthConfigFile {
    fn into_config(self) -> Result<AuthConfig, AppError> {
        if self.format_version != WORKSPACE_FORMAT_VERSION {
            return Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "Authentication file formatVersion is not supported",
                false,
            ));
        }
        if !is_safe_auth_id(&self.id) {
            return Err(AppError::storage(
                "Stored authentication configuration has an invalid id",
            ));
        }
        if self.revision.is_empty() {
            return Err(AppError::storage(
                "Stored authentication configuration has an empty revision",
            ));
        }
        let AuthConfigFile {
            format_version: _,
            id,
            revision,
            name,
            auth_type,
            token_secret_ref,
            username,
            password_secret_ref,
            api_key_name,
            api_key_location,
            api_key_value_secret_ref,
        } = self;
        let parse_ref = |raw: Option<String>| -> Result<SecretRef, AppError> {
            let raw = raw.ok_or_else(invalid_stored_auth)?;
            SecretRef::parse(&raw).map_err(|_| invalid_stored_auth())
        };
        let has_api_extras = api_key_name.is_some()
            || api_key_location.is_some()
            || api_key_value_secret_ref.is_some();
        let params = match auth_type {
            AuthTypeFile::Bearer => {
                if username.is_some() || password_secret_ref.is_some() || has_api_extras {
                    return Err(invalid_stored_auth());
                }
                AuthParams::Bearer {
                    token_secret_ref: parse_ref(token_secret_ref)?,
                }
            }
            AuthTypeFile::Basic => {
                if token_secret_ref.is_some() || has_api_extras {
                    return Err(invalid_stored_auth());
                }
                AuthParams::Basic {
                    username: username.ok_or_else(invalid_stored_auth)?,
                    password_secret_ref: parse_ref(password_secret_ref)?,
                }
            }
            AuthTypeFile::ApiKey => {
                if token_secret_ref.is_some() || username.is_some() || password_secret_ref.is_some()
                {
                    return Err(invalid_stored_auth());
                }
                AuthParams::ApiKey {
                    api_key_name: api_key_name.ok_or_else(invalid_stored_auth)?,
                    api_key_location: api_key_location.ok_or_else(invalid_stored_auth)?.into(),
                    api_key_value_secret_ref: parse_ref(api_key_value_secret_ref)?,
                }
            }
        };
        let config = AuthConfig {
            id: AuthId(id),
            name,
            revision,
            params,
        };
        if !validate_auth_config(&config).is_empty() {
            return Err(invalid_stored_auth());
        }
        Ok(config)
    }

    fn from_config(config: &AuthConfig) -> Self {
        let mut file = Self {
            format_version: WORKSPACE_FORMAT_VERSION,
            id: config.id.0.clone(),
            revision: config.revision.clone(),
            name: config.name.clone(),
            auth_type: config.auth_type().into(),
            token_secret_ref: None,
            username: None,
            password_secret_ref: None,
            api_key_name: None,
            api_key_location: None,
            api_key_value_secret_ref: None,
        };
        match &config.params {
            AuthParams::Bearer { token_secret_ref } => {
                file.token_secret_ref = Some(token_secret_ref.to_uri());
            }
            AuthParams::Basic {
                username,
                password_secret_ref,
            } => {
                file.username = Some(username.clone());
                file.password_secret_ref = Some(password_secret_ref.to_uri());
            }
            AuthParams::ApiKey {
                api_key_name,
                api_key_location,
                api_key_value_secret_ref,
            } => {
                file.api_key_name = Some(api_key_name.clone());
                file.api_key_location = Some((*api_key_location).into());
                file.api_key_value_secret_ref = Some(api_key_value_secret_ref.to_uri());
            }
        }
        file
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SecretCleanupFile {
    version: u32,
    #[serde(default)]
    prefixes: Vec<String>,
    #[serde(default)]
    accounts: Vec<String>,
}

/// Legacy-shaped collection file kept for existing recovery tests. Production reads go through
/// `read_collection_structure`, which accepts both legacy `requestIds` and the new `nodes` shape.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CollectionFile {
    format_version: u32,
    id: String,
    name: String,
    request_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum CollectionNodeFile {
    Folder {
        id: String,
        name: String,
        children: Vec<CollectionNodeFile>,
    },
    Request {
        request_id: String,
    },
}

impl From<CollectionNode> for CollectionNodeFile {
    fn from(value: CollectionNode) -> Self {
        match value {
            CollectionNode::Folder { id, name, children } => Self::Folder {
                id,
                name,
                children: children.into_iter().map(Into::into).collect(),
            },
            CollectionNode::Request { request_id } => Self::Request { request_id },
        }
    }
}

impl From<CollectionNodeFile> for CollectionNode {
    fn from(value: CollectionNodeFile) -> Self {
        match value {
            CollectionNodeFile::Folder { id, name, children } => Self::Folder {
                id,
                name,
                children: children.into_iter().map(Into::into).collect(),
            },
            CollectionNodeFile::Request { request_id } => Self::Request { request_id },
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CollectionFileRead {
    format_version: u32,
    id: String,
    name: String,
    #[serde(default)]
    revision: Option<String>,
    #[serde(default)]
    nodes: Option<Vec<CollectionNodeFile>>,
    #[serde(default)]
    request_ids: Option<Vec<String>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CollectionFileWrite<'a> {
    format_version: u32,
    id: &'a str,
    name: &'a str,
    revision: &'a str,
    nodes: &'a [CollectionNodeFile],
}

#[derive(Debug, Clone)]
struct ParsedCollection {
    id: String,
    name: String,
    /// `None` only for legacy `requestIds` files that were never rewritten.
    revision: Option<String>,
    nodes: Vec<CollectionNode>,
}

impl ParsedCollection {
    fn request_ids(&self) -> Vec<String> {
        collection_request_ids(&self.nodes)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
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

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum BodyKindFile {
    #[default]
    None,
    Json,
    Raw,
    FormUrlEncoded,
    Xml,
    Binary,
    Graphql,
    FormData,
}

impl From<BodyKind> for BodyKindFile {
    fn from(value: BodyKind) -> Self {
        match value {
            BodyKind::None => Self::None,
            BodyKind::Json => Self::Json,
            BodyKind::Raw => Self::Raw,
            BodyKind::FormUrlEncoded => Self::FormUrlEncoded,
            BodyKind::Xml => Self::Xml,
            BodyKind::Binary => Self::Binary,
            BodyKind::Graphql => Self::Graphql,
            BodyKind::FormData => Self::FormData,
        }
    }
}

impl From<BodyKindFile> for BodyKind {
    fn from(value: BodyKindFile) -> Self {
        match value {
            BodyKindFile::None => Self::None,
            BodyKindFile::Json => Self::Json,
            BodyKindFile::Raw => Self::Raw,
            BodyKindFile::FormUrlEncoded => BodyKind::FormUrlEncoded,
            BodyKindFile::Xml => BodyKind::Xml,
            BodyKindFile::Binary => BodyKind::Binary,
            BodyKindFile::Graphql => BodyKind::Graphql,
            BodyKindFile::FormData => BodyKind::FormData,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum MultipartFieldKindFile {
    Text,
    File,
}

impl From<MultipartFieldKind> for MultipartFieldKindFile {
    fn from(value: MultipartFieldKind) -> Self {
        match value {
            MultipartFieldKind::Text => Self::Text,
            MultipartFieldKind::File => Self::File,
        }
    }
}

impl From<MultipartFieldKindFile> for MultipartFieldKind {
    fn from(value: MultipartFieldKindFile) -> Self {
        match value {
            MultipartFieldKindFile::Text => MultipartFieldKind::Text,
            MultipartFieldKindFile::File => MultipartFieldKind::File,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MultipartFieldFile {
    key: String,
    kind: MultipartFieldKindFile,
    value: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    content_type: Option<String>,
    enabled: bool,
}

impl From<&MultipartField> for MultipartFieldFile {
    fn from(value: &MultipartField) -> Self {
        Self {
            key: value.key.clone(),
            kind: value.kind.into(),
            value: value.value.clone(),
            file_name: value.file_name.clone(),
            content_type: value.content_type.clone(),
            enabled: value.enabled,
        }
    }
}

impl From<MultipartFieldFile> for MultipartField {
    fn from(value: MultipartFieldFile) -> Self {
        Self {
            key: value.key,
            kind: value.kind.into(),
            value: value.value,
            file_name: value.file_name,
            content_type: value.content_type,
            enabled: value.enabled,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RequestFile {
    format_version: u32,
    id: String,
    revision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    method: String,
    url: String,
    query: Vec<KeyValueFile>,
    headers: Vec<KeyValueFile>,
    #[serde(default)]
    body_kind: BodyKindFile,
    body: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    form_fields: Vec<KeyValueFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    path_params: Vec<KeyValueFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    multipart_fields: Vec<MultipartFieldFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    body_file_name: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    graphql_variables: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    graphql_operation_name: Option<String>,
    pre_request_script: Option<String>,
    post_response_script: Option<String>,
    timeout_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    auth_ref: Option<String>,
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
        if let Some(name) = &self.name {
            let normalized = normalize_request_name(name)
                .map_err(|_| AppError::storage("Stored request has an invalid name"))?;
            if normalized != *name {
                return Err(AppError::storage("Stored request has an invalid name"));
            }
        }
        let body_kind: BodyKind = self.body_kind.into();
        let path_params: Vec<KeyValue> = self.path_params.into_iter().map(Into::into).collect();
        let multipart_fields: Vec<MultipartField> =
            self.multipart_fields.into_iter().map(Into::into).collect();
        if !validate_request_extension_fields(
            &path_params,
            &multipart_fields,
            body_kind,
            &self.body,
            self.body_file_name.as_deref(),
            &self.graphql_variables,
            self.graphql_operation_name.as_deref(),
        )
        .is_empty()
        {
            return Err(AppError::storage(
                "Stored request has invalid body or parameter fields",
            ));
        }
        Ok(RequestDefinition {
            id: RequestId(self.id),
            revision: self.revision,
            name: self.name,
            method: normalize_method(&self.method),
            url: self.url,
            query: self.query.into_iter().map(Into::into).collect(),
            headers: self.headers.into_iter().map(Into::into).collect(),
            body_kind,
            body: self.body,
            form_fields: self.form_fields.into_iter().map(Into::into).collect(),
            path_params,
            multipart_fields,
            body_file_name: self.body_file_name,
            graphql_variables: self.graphql_variables,
            graphql_operation_name: self.graphql_operation_name,
            hooks: RequestHooks {
                pre_request: self.pre_request_script,
                post_response: self.post_response_script,
            },
            timeout_ms: self.timeout_ms,
            auth_ref: self.auth_ref,
        })
    }

    fn from_draft(id: String, revision: String, draft: &RequestDraft) -> Self {
        Self {
            format_version: WORKSPACE_FORMAT_VERSION,
            id,
            revision,
            name: draft.name.clone(),
            method: normalize_method(&draft.method),
            url: draft.url.clone(),
            query: draft.query.iter().map(Into::into).collect(),
            headers: draft.headers.iter().map(Into::into).collect(),
            body_kind: draft.body_kind.into(),
            body: draft.body.clone(),
            form_fields: draft.form_fields.iter().map(Into::into).collect(),
            path_params: draft.path_params.iter().map(Into::into).collect(),
            multipart_fields: draft.multipart_fields.iter().map(Into::into).collect(),
            body_file_name: draft.body_file_name.clone(),
            graphql_variables: draft.graphql_variables.clone(),
            graphql_operation_name: draft.graphql_operation_name.clone(),
            pre_request_script: draft.hooks.pre_request.clone(),
            post_response_script: draft.hooks.post_response.clone(),
            timeout_ms: draft.timeout_ms,
            auth_ref: draft.auth_ref.clone(),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SavedExampleRequestFile {
    method: String,
    url: String,
    query: Vec<KeyValueFile>,
    headers: Vec<KeyValueFile>,
    body_kind: BodyKindFile,
    body: String,
    form_fields: Vec<KeyValueFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    path_params: Vec<KeyValueFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    multipart_fields: Vec<MultipartFieldFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    body_file_name: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    graphql_variables: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    graphql_operation_name: Option<String>,
    pre_request_script: Option<String>,
    post_response_script: Option<String>,
    timeout_ms: u64,
    auth_ref: Option<String>,
}

impl SavedExampleRequestFile {
    fn from_domain(request: &SavedExampleRequest) -> Self {
        Self {
            method: normalize_method(&request.method),
            url: request.url.clone(),
            query: request.query.iter().map(Into::into).collect(),
            headers: request.headers.iter().map(Into::into).collect(),
            body_kind: request.body_kind.into(),
            body: request.body.clone(),
            form_fields: request.form_fields.iter().map(Into::into).collect(),
            path_params: request.path_params.iter().map(Into::into).collect(),
            multipart_fields: request.multipart_fields.iter().map(Into::into).collect(),
            body_file_name: request.body_file_name.clone(),
            graphql_variables: request.graphql_variables.clone(),
            graphql_operation_name: request.graphql_operation_name.clone(),
            pre_request_script: request.pre_request_script.clone(),
            post_response_script: request.post_response_script.clone(),
            timeout_ms: request.timeout_ms,
            auth_ref: request.auth_ref.clone(),
        }
    }

    fn into_domain(self) -> SavedExampleRequest {
        SavedExampleRequest {
            method: normalize_method(&self.method),
            url: self.url,
            query: self.query.into_iter().map(Into::into).collect(),
            headers: self.headers.into_iter().map(Into::into).collect(),
            body_kind: self.body_kind.into(),
            body: self.body,
            form_fields: self.form_fields.into_iter().map(Into::into).collect(),
            path_params: self.path_params.into_iter().map(Into::into).collect(),
            multipart_fields: self.multipart_fields.into_iter().map(Into::into).collect(),
            body_file_name: self.body_file_name,
            graphql_variables: self.graphql_variables,
            graphql_operation_name: self.graphql_operation_name,
            pre_request_script: self.pre_request_script,
            post_response_script: self.post_response_script,
            timeout_ms: self.timeout_ms,
            auth_ref: self.auth_ref,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SavedResponseHeaderFile {
    key: String,
    value: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SavedExampleResponseFile {
    status: u16,
    headers: Vec<SavedResponseHeaderFile>,
    body: String,
    body_truncated: bool,
    body_invalid_utf8: bool,
    body_bytes: String,
    duration_ms: Option<String>,
}

fn parse_canonical_decimal_u64(raw: &str) -> Option<u64> {
    if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if raw.len() > 1 && raw.starts_with('0') {
        return None;
    }
    raw.parse::<u64>().ok()
}

impl SavedExampleResponseFile {
    fn from_domain(response: &SavedExampleResponse) -> Self {
        Self {
            status: response.status,
            headers: response
                .headers
                .iter()
                .map(|header| SavedResponseHeaderFile {
                    key: header.key.clone(),
                    value: header.value.clone(),
                })
                .collect(),
            body: response.body.clone(),
            body_truncated: response.body_truncated,
            body_invalid_utf8: response.body_invalid_utf8,
            body_bytes: response.body_bytes.to_string(),
            duration_ms: response.duration_ms.map(|value| value.to_string()),
        }
    }

    fn into_domain(self) -> Result<SavedExampleResponse, AppError> {
        let body_bytes = parse_canonical_decimal_u64(&self.body_bytes)
            .ok_or_else(|| AppError::storage("Saved example response bodyBytes is invalid"))?;
        let duration_ms = match self.duration_ms {
            Some(raw) => Some(parse_canonical_decimal_u64(&raw).ok_or_else(|| {
                AppError::storage("Saved example response durationMs is invalid")
            })?),
            None => None,
        };
        Ok(SavedExampleResponse {
            status: self.status,
            headers: self
                .headers
                .into_iter()
                .map(|header| SavedResponseHeader {
                    key: header.key,
                    value: header.value,
                })
                .collect(),
            body: self.body,
            body_truncated: self.body_truncated,
            body_invalid_utf8: self.body_invalid_utf8,
            body_bytes,
            duration_ms,
        })
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SavedExampleFile {
    format_version: u32,
    id: String,
    request_id: String,
    revision: String,
    order: u32,
    name: String,
    request: SavedExampleRequestFile,
    #[serde(default)]
    response: Option<SavedExampleResponseFile>,
}

impl SavedExampleFile {
    #[allow(clippy::too_many_arguments)]
    fn from_parts(
        id: String,
        request_id: String,
        revision: String,
        order: u32,
        name: String,
        request: &SavedExampleRequest,
        response: Option<&SavedExampleResponse>,
    ) -> Self {
        Self {
            format_version: WORKSPACE_FORMAT_VERSION,
            id,
            request_id,
            revision,
            order,
            name,
            request: SavedExampleRequestFile::from_domain(request),
            response: response.map(SavedExampleResponseFile::from_domain),
        }
    }

    fn into_domain(
        self,
        expected_request_id: &str,
        expected_example_id: &str,
    ) -> Result<SavedExample, AppError> {
        if self.format_version != WORKSPACE_FORMAT_VERSION {
            return Err(AppError::storage(
                "Saved example file formatVersion is not supported",
            ));
        }
        if !is_safe_example_id(&self.id) || self.id != expected_example_id {
            return Err(AppError::storage(
                "Saved example file id does not match its filename",
            ));
        }
        if !is_safe_local_id(&self.request_id)
            || !self.request_id.starts_with("req-")
            || self.request_id != expected_request_id
        {
            return Err(AppError::storage(
                "Saved example requestId does not match its location",
            ));
        }
        if !is_safe_revision(&self.revision) {
            return Err(AppError::storage("Saved example has an invalid revision"));
        }
        if self.order == 0 {
            return Err(AppError::storage("Saved example order must be at least 1"));
        }
        let name = normalize_example_name(&self.name)
            .map_err(|_| AppError::storage("Saved example has an invalid name"))?;
        if name != self.name {
            return Err(AppError::storage("Saved example has an invalid name"));
        }
        let request = self.request.into_domain();
        if !validate_saved_example_request_storage(&request).is_empty() {
            return Err(AppError::storage(
                "Saved example request snapshot is invalid",
            ));
        }
        let response = match self.response {
            Some(response) => Some(response.into_domain()?),
            None => None,
        };
        if let Some(response) = &response {
            if !validate_saved_example_response(response).is_empty() {
                return Err(AppError::storage(
                    "Saved example response snapshot is invalid",
                ));
            }
        }
        Ok(SavedExample {
            id: self.id,
            request_id: self.request_id,
            revision: self.revision,
            order: self.order,
            name,
            request,
            response,
        })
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

    fn request_dir_path(&self, collection_id: &str, request_id: &str) -> PathBuf {
        self.collection_dir(collection_id)
            .join("requests")
            .join(request_id)
    }

    fn examples_dir_path(&self, collection_id: &str, request_id: &str) -> PathBuf {
        self.request_dir_path(collection_id, request_id)
            .join("examples")
    }

    fn example_file_path(
        &self,
        collection_id: &str,
        request_id: &str,
        example_id: &str,
    ) -> PathBuf {
        self.examples_dir_path(collection_id, request_id)
            .join(format!("{example_id}.yaml"))
    }

    fn environments_dir(&self) -> PathBuf {
        self.root.join("environments")
    }

    fn environment_path(&self, environment_id: &str) -> PathBuf {
        self.environments_dir()
            .join(format!("{environment_id}.yaml"))
    }

    fn auth_configs_dir(&self) -> PathBuf {
        self.root.join("authConfigs")
    }

    fn auth_config_path(&self, auth_id: &str) -> PathBuf {
        self.auth_configs_dir().join(format!("{auth_id}.yaml"))
    }

    fn secret_cleanup_path(&self) -> PathBuf {
        self.state_dir().join("keychain-cleanup.json")
    }

    fn seed_request(&self, request_id: &str) -> RequestFile {
        let draft = RequestDraft {
            id: None,
            name: None,
            method: "GET".to_owned(),
            url: "http://127.0.0.1:8787/ok".to_owned(),
            query: vec![],
            headers: vec![KeyValue::enabled("Accept", "application/json")],
            body_kind: BodyKind::None,
            body: String::new(),
            form_fields: vec![],
            path_params: vec![],
            multipart_fields: vec![],
            body_file_name: None,
            graphql_variables: String::new(),
            graphql_operation_name: None,
            hooks: RequestHooks::default(),
            timeout_ms: 30_000,
            base_revision: None,
            auth_ref: None,
        };
        RequestFile::from_draft(request_id.to_owned(), self.ids.next_id("rev"), &draft)
    }

    fn seed_collection(&self, request_id: &str) -> CollectionFile {
        CollectionFile {
            format_version: WORKSPACE_FORMAT_VERSION,
            id: DEFAULT_COLLECTION_ID.to_owned(),
            name: "Default".to_owned(),
            request_ids: vec![request_id.to_owned()],
        }
    }

    fn seed_environment(&self, environment_id: &str) -> EnvironmentFile {
        EnvironmentFile {
            format_version: WORKSPACE_FORMAT_VERSION,
            id: environment_id.to_owned(),
            revision: self.ids.next_id("rev"),
            name: "Default".to_owned(),
            variables: Vec::new(),
        }
    }

    fn workspace_file(&self, workspace_id: &str) -> WorkspaceFile {
        WorkspaceFile {
            format_version: WORKSPACE_FORMAT_VERSION,
            id: workspace_id.to_owned(),
            name: "Local Workspace".to_owned(),
            collections: vec![DEFAULT_COLLECTION_ID.to_owned()],
            environments: vec![DEFAULT_ENVIRONMENT_ID.to_owned()],
            active_environment: Some(DEFAULT_ENVIRONMENT_ID.to_owned()),
            environments_field_present: true,
            auth_configs: Vec::new(),
            auth_configs_field_present: false,
        }
    }

    fn prepare_workspace(&self) -> Result<(), AppError> {
        self.cleanup_workspace_temp_files();
        self.recover_pending_transaction()?;
        self.ensure_initialized()?;
        self.ensure_legacy_default_environment()?;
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
            PendingTx::CreateEnvironment { environment_id } => {
                self.recover_create_environment(&environment_id)
            }
            PendingTx::DeleteEnvironment { environment_id } => {
                self.recover_delete_environment(&environment_id)
            }
            PendingTx::CreateAuthConfig { auth_id } => self.recover_create_auth_config(&auth_id),
            PendingTx::DeleteAuthConfig { auth_id } => self.recover_delete_auth_config(&auth_id),
            PendingTx::CreateCollection { collection_id } => {
                self.recover_create_collection(&collection_id)
            }
            PendingTx::DeleteCollection { collection_id } => {
                self.recover_delete_collection(&collection_id)
            }
            PendingTx::DeleteRequest {
                collection_id,
                request_id,
            } => self.recover_delete_request(&collection_id, &request_id),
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
        if self.read_environment_file(DEFAULT_ENVIRONMENT_ID).is_err() {
            let environment = self.seed_environment(DEFAULT_ENVIRONMENT_ID);
            self.write_yaml_checked(&self.environment_path(DEFAULT_ENVIRONMENT_ID), &environment)?;
        }
        let workspace = self.workspace_file(workspace_id);
        self.write_workspace_file_checked(&workspace)?;
        self.remove_journal_if_exists()
    }

    fn recover_create_environment(&self, environment_id: &str) -> Result<(), AppError> {
        let mut workspace = self.read_workspace_file()?;
        if workspace.environments.iter().any(|id| id == environment_id) {
            if self.read_environment_file(environment_id).is_ok() {
                // apix.yaml references a valid environment file: the create committed.
                return self.remove_journal_if_exists();
            }
            // Dangling reference: drop it, adjust the active pointer, then remove the bad file.
            workspace.environments.retain(|id| id != environment_id);
            if workspace.active_environment.as_deref() == Some(environment_id) {
                workspace.active_environment = workspace.environments.first().cloned();
            }
            self.write_workspace_file_checked(&workspace)?;
            let _ = fs::remove_file(self.environment_path(environment_id));
            self.remove_journal_if_exists()
        } else {
            // Not committed: remove the orphan environment file before clearing the record.
            remove_env_file_for_rollback(&self.environment_path(environment_id))?;
            self.remove_journal_if_exists()
        }
    }

    fn recover_delete_environment(&self, environment_id: &str) -> Result<(), AppError> {
        let mut workspace = self.read_workspace_file()?;
        if workspace.environments.iter().any(|id| id == environment_id) {
            if self.read_environment_file(environment_id).is_ok() {
                // apix.yaml still references a valid environment: the delete did not commit.
                return self.remove_journal_if_exists();
            }
            // Referenced but missing/corrupt file: repair the dangling reference.
            workspace.environments.retain(|id| id != environment_id);
            if workspace.active_environment.as_deref() == Some(environment_id) {
                workspace.active_environment = workspace.environments.first().cloned();
            }
            self.write_workspace_file_checked(&workspace)?;
            let _ = fs::remove_file(self.environment_path(environment_id));
            self.remove_journal_if_exists()
        } else {
            // Committed: remove any leftover environment file, keeping the record on failure.
            remove_env_file_for_rollback(&self.environment_path(environment_id))?;
            self.remove_journal_if_exists()
        }
    }

    fn recover_create_auth_config(&self, auth_id: &str) -> Result<(), AppError> {
        let mut workspace = self.read_workspace_file()?;
        if workspace.auth_configs.iter().any(|id| id == auth_id) {
            if self.read_auth_config_file(auth_id).is_ok() {
                // apix.yaml references a valid auth config: the create committed.
                return self.remove_journal_if_exists();
            }
            // Dangling reference: drop it, then remove the unreadable file.
            workspace.auth_configs.retain(|id| id != auth_id);
            workspace.auth_configs_field_present = true;
            self.write_workspace_file_checked(&workspace)?;
            let _ = fs::remove_file(self.auth_config_path(auth_id));
            self.remove_journal_if_exists()
        } else {
            // Not committed: remove the orphan auth config file before clearing the record.
            remove_auth_file_for_rollback(&self.auth_config_path(auth_id))?;
            self.remove_journal_if_exists()
        }
    }

    fn recover_delete_auth_config(&self, auth_id: &str) -> Result<(), AppError> {
        let mut workspace = self.read_workspace_file()?;
        if workspace.auth_configs.iter().any(|id| id == auth_id) {
            if self.read_auth_config_file(auth_id).is_ok() {
                // apix.yaml still references a valid auth config: the delete did not commit.
                return self.remove_journal_if_exists();
            }
            // Referenced but missing/corrupt file: repair the dangling reference.
            workspace.auth_configs.retain(|id| id != auth_id);
            workspace.auth_configs_field_present = true;
            self.write_workspace_file_checked(&workspace)?;
            let _ = fs::remove_file(self.auth_config_path(auth_id));
            self.remove_journal_if_exists()
        } else {
            // Committed: remove any leftover auth config file, keeping the record on failure.
            remove_auth_file_for_rollback(&self.auth_config_path(auth_id))?;
            self.remove_journal_if_exists()
        }
    }

    fn ensure_legacy_default_environment(&self) -> Result<(), AppError> {
        let mut workspace = self.read_workspace_file()?;
        if workspace.environments_field_present {
            return Ok(());
        }
        // Legacy workspace (missing both environment fields): write a default environment file
        // and add the optional fields without touching collections/id/name.
        let environment_id = DEFAULT_ENVIRONMENT_ID.to_owned();
        let env_path = self.environment_path(&environment_id);
        let existing_environment = if env_path.exists() {
            Some(self.read_environment_file(&environment_id)?)
        } else {
            None
        };
        let record = PendingTransaction::create_environment(&environment_id);
        self.write_journal(&record)?;
        let write_result = (|| -> Result<(), AppError> {
            if existing_environment.is_none() {
                fs::create_dir_all(self.environments_dir())
                    .map_err(|_| AppError::storage("Failed to create environment directory"))?;
                let seed = self.seed_environment(&environment_id);
                self.write_yaml_checked(&env_path, &seed)?;
            }
            workspace.environments_field_present = true;
            if !workspace
                .environments
                .iter()
                .any(|id| id == &environment_id)
            {
                workspace.environments.push(environment_id.clone());
            }
            if workspace.active_environment.is_none() {
                workspace.active_environment = Some(environment_id.clone());
            }
            self.write_workspace_file_checked(&workspace)
        })();
        match write_result {
            Ok(()) => {
                let _ = self.remove_journal_if_exists();
                Ok(())
            }
            Err(error) => {
                if existing_environment.is_none() && remove_env_file_for_rollback(&env_path).is_ok()
                {
                    let _ = self.remove_journal_if_exists();
                }
                Err(error)
            }
        }
    }

    fn recover_create_request(
        &self,
        collection_id: &str,
        request_id: &str,
    ) -> Result<(), AppError> {
        match self.read_collection_structure(collection_id) {
            Ok(mut collection) => {
                if tree_contains_request(&collection.nodes, request_id) {
                    if self.read_request_file(collection_id, request_id).is_ok() {
                        // Collection pointer + valid request file: the create committed.
                        return self.remove_journal_if_exists();
                    }
                    // Dangling reference created by this transaction: drop the reference and
                    // overwrite the collection atomically (upgraded to the new format) before
                    // clearing the record.
                    remove_node_from_tree(&mut collection.nodes, "request", request_id);
                    if !validate_collection_tree(&collection.nodes).is_empty() {
                        return Err(AppError::storage("Collection tree is invalid"));
                    }
                    self.write_collection_nodes(
                        collection_id,
                        &collection.name,
                        &collection.nodes,
                    )?;
                    let _ = fs::remove_file(self.request_path(collection_id, request_id));
                    self.remove_journal_if_exists()
                } else {
                    // Not committed: remove the orphan request file and its own (empty) example
                    // directory to return to pre-operation state. Other requests are untouched.
                    // If deletion fails the record is kept for the next open retry.
                    self.remove_request_file_for_rollback(collection_id, request_id)?;
                    self.remove_request_dir_for_rollback(collection_id, request_id)?;
                    self.remove_journal_if_exists()
                }
            }
            Err(_) => {
                // Collection missing/unreadable: drop the uncommitted file (best effort) and the
                // record; the normal open path surfaces the underlying collection error.
                let _ = fs::remove_file(self.request_path(collection_id, request_id));
                let _ = fs::remove_dir_all(self.request_dir_path(collection_id, request_id));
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

    fn remove_request_dir_for_rollback(
        &self,
        collection_id: &str,
        request_id: &str,
    ) -> Result<(), AppError> {
        match fs::remove_dir_all(self.request_dir_path(collection_id, request_id)) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(AppError::storage(
                "Failed to remove request example directory",
            )),
        }
    }

    fn read_example_file(
        &self,
        collection_id: &str,
        request_id: &str,
        example_id: &str,
    ) -> Result<SavedExample, AppError> {
        let path = self.example_file_path(collection_id, request_id, example_id);
        let raw = match fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(AppError::example_not_found());
            }
            Err(_) => return Err(AppError::storage("Failed to read saved example file")),
        };
        let file: SavedExampleFile = serde_yaml_ng::from_str(&raw)
            .map_err(|_| AppError::storage("Saved example file is not valid YAML"))?;
        file.into_domain(request_id, example_id)
    }

    fn example_exists_for_another_request(&self, request_id: &str, example_id: &str) -> bool {
        let Ok(workspace) = self.read_workspace_file() else {
            return false;
        };
        for collection_id in workspace.collections {
            let Ok(collection) = self.read_collection_structure(&collection_id) else {
                continue;
            };
            for candidate in collection.request_ids() {
                if candidate == request_id {
                    continue;
                }
                if self
                    .example_file_path(&collection_id, &candidate, example_id)
                    .is_file()
                {
                    return true;
                }
            }
        }
        false
    }

    fn list_example_file_ids(
        &self,
        collection_id: &str,
        request_id: &str,
    ) -> Result<Vec<String>, AppError> {
        let directory = self.examples_dir_path(collection_id, request_id);
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(_) => return Err(AppError::storage("Failed to read saved examples directory")),
        };
        let mut ids = Vec::new();
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(_) => return Err(AppError::storage("Failed to read saved examples directory")),
            };
            let file_type = match entry.file_type() {
                Ok(file_type) => file_type,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(_) => return Err(AppError::storage("Failed to read saved examples directory")),
            };
            if !file_type.is_file() {
                continue;
            }
            let file_name = entry.file_name();
            let Some(file_name) = file_name.to_str() else {
                return Err(AppError::storage("Saved example file name is invalid"));
            };
            let Some(example_id) = file_name.strip_suffix(".yaml") else {
                continue;
            };
            ids.push(example_id.to_owned());
        }
        Ok(ids)
    }

    fn read_example_summaries_for_ids(
        &self,
        collection_id: &str,
        request_id: &str,
        ids: impl IntoIterator<Item = String>,
    ) -> Result<Vec<SavedExampleSummary>, AppError> {
        let mut summaries = Vec::new();
        for example_id in ids {
            match self.read_example_file(collection_id, request_id, &example_id) {
                Ok(example) => summaries.push(example.summary()),
                // A concurrent delete can remove an entry between directory enumeration and
                // file read; a read-only list skips the vanished entry instead of failing.
                Err(error) if error.code == error_codes::EXAMPLE_NOT_FOUND => continue,
                Err(error) => return Err(error),
            }
        }
        summaries.sort_by(|left, right| {
            left.order
                .cmp(&right.order)
                .then_with(|| left.id.cmp(&right.id))
        });
        Ok(summaries)
    }

    fn read_example_summaries(
        &self,
        collection_id: &str,
        request_id: &str,
    ) -> Result<Vec<SavedExampleSummary>, AppError> {
        let ids = self.list_example_file_ids(collection_id, request_id)?;
        self.read_example_summaries_for_ids(collection_id, request_id, ids)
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
            fs::create_dir_all(self.environments_dir())
                .map_err(|_| AppError::storage("Failed to create environment directory"))?;
            let seed = self.seed_request(&request_id);
            self.write_yaml_checked(
                &self.request_path(DEFAULT_COLLECTION_ID, &request_id),
                &seed,
            )?;
            let collection = self.seed_collection(&request_id);
            self.write_yaml_checked(&self.collection_path(DEFAULT_COLLECTION_ID), &collection)?;
            let environment = self.seed_environment(DEFAULT_ENVIRONMENT_ID);
            self.write_yaml_checked(&self.environment_path(DEFAULT_ENVIRONMENT_ID), &environment)?;
            let workspace = self.workspace_file(&workspace_id);
            self.write_workspace_file_checked(&workspace)?;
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
        if remove_file_if_exists(&self.environment_path(DEFAULT_ENVIRONMENT_ID)).is_err() {
            failed = true;
        }
        let collection_dir = self.collection_dir(DEFAULT_COLLECTION_ID);
        let _ = fs::remove_dir(collection_dir.join("requests"));
        let _ = fs::remove_dir(&collection_dir);
        let _ = fs::remove_dir(self.environments_dir());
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
        let read: WorkspaceFileRead = serde_yaml_ng::from_str(&raw)
            .map_err(|_| AppError::storage("Workspace file is not valid YAML"))?;
        if read.format_version != WORKSPACE_FORMAT_VERSION {
            return Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "Workspace formatVersion is not supported",
                false,
            ));
        }
        let environments_field_present = read.environments.is_some();
        let environments = read.environments.unwrap_or_default();
        if environments.iter().any(|id| !is_safe_environment_id(id)) {
            return Err(AppError::storage("Workspace environment id is invalid"));
        }
        let mut seen = std::collections::BTreeSet::new();
        if environments.iter().any(|id| !seen.insert(id.as_str())) {
            return Err(AppError::storage(
                "Workspace environment list contains duplicates",
            ));
        }
        let auth_configs_field_present = read.auth_configs.is_some();
        let auth_configs = read.auth_configs.unwrap_or_default();
        if auth_configs.iter().any(|id| !is_safe_auth_id(id)) {
            return Err(AppError::storage(
                "Workspace authentication configuration id is invalid",
            ));
        }
        let mut seen_auth = std::collections::BTreeSet::new();
        if auth_configs.iter().any(|id| !seen_auth.insert(id.as_str())) {
            return Err(AppError::storage(
                "Workspace authentication configuration list contains duplicates",
            ));
        }
        if let Some(active) = &read.active_environment {
            if !environments.iter().any(|id| id == active) {
                return Err(AppError::storage(
                    "Workspace active environment reference is invalid",
                ));
            }
        }
        Ok(WorkspaceFile {
            format_version: read.format_version,
            id: read.id,
            name: read.name,
            collections: read.collections,
            environments,
            active_environment: read.active_environment,
            environments_field_present,
            auth_configs,
            auth_configs_field_present,
        })
    }

    fn write_workspace_file_checked(&self, workspace: &WorkspaceFile) -> Result<(), AppError> {
        self.write_yaml_checked(&self.workspace_path(), &workspace.to_write())
    }

    fn read_environment_file(&self, environment_id: &str) -> Result<Environment, AppError> {
        if !is_safe_environment_id(environment_id) {
            return Err(AppError::storage("Workspace environment id is invalid"));
        }
        let path = self.environment_path(environment_id);
        let raw = match fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(AppError::storage("Failed to read environment file"));
            }
            Err(_) => return Err(AppError::storage("Failed to read environment file")),
        };
        let file: EnvironmentFile = serde_yaml_ng::from_str(&raw)
            .map_err(|_| AppError::storage("Environment file is not valid YAML"))?;
        if file.id != environment_id {
            return Err(AppError::storage(
                "Environment file id does not match its filename",
            ));
        }
        file.into_environment()
    }

    fn environment_list_from_workspace(
        &self,
        workspace: &WorkspaceFile,
    ) -> Result<EnvironmentList, AppError> {
        let mut environments = Vec::with_capacity(workspace.environments.len());
        for environment_id in &workspace.environments {
            environments.push(self.read_environment_file(environment_id)?);
        }
        Ok(EnvironmentList {
            environments,
            active_environment_id: workspace.active_environment.clone().map(EnvironmentId),
        })
    }

    fn read_environment_list(&self) -> Result<(WorkspaceFile, EnvironmentList), AppError> {
        let workspace = self.read_workspace_file()?;
        let list = self.environment_list_from_workspace(&workspace)?;
        Ok((workspace, list))
    }

    fn read_auth_config_file(&self, auth_id: &str) -> Result<AuthConfig, AppError> {
        if !is_safe_auth_id(auth_id) {
            return Err(AppError::storage(
                "Workspace authentication configuration id is invalid",
            ));
        }
        let path = self.auth_config_path(auth_id);
        let raw = match fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(AppError::storage(
                    "Failed to read authentication configuration file",
                ));
            }
            Err(_) => {
                return Err(AppError::storage(
                    "Failed to read authentication configuration file",
                ));
            }
        };
        let file: AuthConfigFile = serde_yaml_ng::from_str(&raw).map_err(|_| {
            AppError::storage("Authentication configuration file is not valid YAML")
        })?;
        if file.id != auth_id {
            return Err(AppError::storage(
                "Authentication configuration file id does not match its filename",
            ));
        }
        file.into_config()
    }

    fn read_auth_config_list(
        &self,
        workspace: &WorkspaceFile,
    ) -> Result<Vec<AuthConfig>, AppError> {
        let mut configs = Vec::with_capacity(workspace.auth_configs.len());
        for auth_id in &workspace.auth_configs {
            configs.push(self.read_auth_config_file(auth_id)?);
        }
        Ok(configs)
    }

    fn read_collection_structure(&self, collection_id: &str) -> Result<ParsedCollection, AppError> {
        if !is_safe_collection_id(collection_id) {
            return Err(AppError::storage("Workspace collection id is invalid"));
        }
        let raw = fs::read_to_string(self.collection_path(collection_id))
            .map_err(|_| AppError::storage("Failed to read collection file"))?;
        // Presence of keys must be checked on the raw YAML mapping: serde deserializes both a
        // missing key and an explicit `null` into `Option::None`, while the format requires
        // distinguishing absent, present-null and present-value.
        let raw_value: serde_yaml_ng::Value = serde_yaml_ng::from_str(&raw)
            .map_err(|_| AppError::storage("Collection file is not valid YAML"))?;
        let mapping = raw_value
            .as_mapping()
            .ok_or_else(|| AppError::storage("Collection file is not valid YAML"))?;
        let mut has_revision = false;
        let mut has_nodes = false;
        let mut has_request_ids = false;
        for key in mapping.keys() {
            match key.as_str() {
                Some("revision") => has_revision = true,
                Some("nodes") => has_nodes = true,
                Some("requestIds") => has_request_ids = true,
                _ => {}
            }
        }
        let read: CollectionFileRead = serde_yaml_ng::from_str(&raw)
            .map_err(|_| AppError::storage("Collection file is not valid YAML"))?;
        if read.format_version != WORKSPACE_FORMAT_VERSION {
            return Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "Collection formatVersion is not supported",
                false,
            ));
        }
        if read.id != collection_id {
            return Err(AppError::storage(
                "Collection file id does not match its layout",
            ));
        }
        let name = normalize_collection_name(&read.name)
            .map_err(|_| AppError::storage("Collection file has an invalid name"))?;
        if name != read.name {
            return Err(AppError::storage("Collection file has an invalid name"));
        }
        let (revision, nodes) = if has_nodes == has_request_ids {
            return Err(AppError::storage(
                "Collection file must contain exactly one of nodes or requestIds",
            ));
        } else if has_nodes {
            let revision = read
                .revision
                .filter(|revision| is_safe_revision(revision))
                .ok_or_else(|| {
                    AppError::storage("Collection file has a missing or invalid revision")
                })?;
            let nodes = read
                .nodes
                .ok_or_else(|| AppError::storage("Collection file nodes must be a list"))?;
            let nodes: Vec<CollectionNode> = nodes.into_iter().map(Into::into).collect();
            let issues = validate_collection_tree(&nodes);
            if !issues.is_empty() {
                return Err(AppError::storage("Collection tree is invalid"));
            }
            validate_collection_node_names(&nodes)?;
            (Some(revision), nodes)
        } else {
            if has_revision {
                return Err(AppError::storage(
                    "Legacy collection file must not contain a revision",
                ));
            }
            let request_ids = read
                .request_ids
                .ok_or_else(|| AppError::storage("Collection file requestIds must be a list"))?;
            let mut seen = std::collections::BTreeSet::new();
            let mut nodes = Vec::with_capacity(request_ids.len());
            for request_id in request_ids {
                if !is_safe_local_id(&request_id) || !request_id.starts_with("req-") {
                    return Err(AppError::storage(
                        "Collection file contains an invalid request id",
                    ));
                }
                if !seen.insert(request_id.clone()) {
                    return Err(AppError::storage(
                        "Collection file contains duplicate request ids",
                    ));
                }
                nodes.push(CollectionNode::Request { request_id });
            }
            let issues = validate_collection_tree(&nodes);
            if !issues.is_empty() {
                return Err(AppError::storage("Collection tree is invalid"));
            }
            (None, nodes)
        };
        if count_collection_nodes(&nodes) > apix_core::domain::limits::MAX_COLLECTION_NODES {
            return Err(AppError::storage("Collection contains too many nodes"));
        }
        Ok(ParsedCollection {
            id: read.id,
            name,
            revision,
            nodes,
        })
    }

    fn validate_collection_requests(
        &self,
        collection_id: &str,
        nodes: &[CollectionNode],
    ) -> Result<(), AppError> {
        for request_id in collection_request_ids(nodes) {
            self.read_request_file(collection_id, &request_id)
                .map_err(|_| AppError::storage("Collection references an unreadable request"))?;
        }
        Ok(())
    }

    fn read_collection(&self, collection_id: &str) -> Result<ParsedCollection, AppError> {
        let parsed = self.read_collection_structure(collection_id)?;
        self.validate_collection_requests(collection_id, &parsed.nodes)?;
        Ok(parsed)
    }

    /// Legacy-shaped view used by existing transaction tests. Production code uses
    /// `read_collection` so tree nodes/revision are preserved.
    #[cfg(test)]
    fn read_collection_file(&self, collection_id: &str) -> Result<CollectionFile, AppError> {
        let parsed = self.read_collection_structure(collection_id)?;
        let request_ids = parsed.request_ids();
        Ok(CollectionFile {
            format_version: WORKSPACE_FORMAT_VERSION,
            id: parsed.id,
            name: parsed.name,
            request_ids,
        })
    }

    fn write_collection_nodes(
        &self,
        collection_id: &str,
        name: &str,
        nodes: &[CollectionNode],
    ) -> Result<String, AppError> {
        let revision = self.ids.next_id("rev");
        let file_nodes: Vec<CollectionNodeFile> = nodes.iter().cloned().map(Into::into).collect();
        let file = CollectionFileWrite {
            format_version: WORKSPACE_FORMAT_VERSION,
            id: collection_id,
            name,
            revision: &revision,
            nodes: &file_nodes,
        };
        self.write_yaml_checked(&self.collection_path(collection_id), &file)?;
        Ok(revision)
    }

    fn check_collection_revision(
        collection: &ParsedCollection,
        base_revision: &Option<String>,
    ) -> Result<(), AppError> {
        if collection.revision != *base_revision {
            return Err(AppError::collection_conflict(
                collection.revision.as_deref(),
            ));
        }
        Ok(())
    }

    fn build_workspace_view(&self) -> Result<WorkspaceView, AppError> {
        let workspace = self.read_workspace_file()?;
        let mut collections = Vec::with_capacity(workspace.collections.len());
        let mut requests = Vec::new();
        let mut seen_requests = std::collections::BTreeSet::new();
        for collection_id in &workspace.collections {
            let collection = self.read_collection(collection_id)?;
            let request_ids = collection.request_ids();
            for request_id in &request_ids {
                if !seen_requests.insert(request_id.clone()) {
                    return Err(AppError::storage(
                        "A request id appears in more than one collection",
                    ));
                }
                let definition = self.read_request_file(collection_id, request_id)?;
                requests.push(definition.summary());
            }
            collections.push(Collection::new(
                collection.id,
                collection.name,
                collection.revision,
                collection.nodes,
            ));
        }
        Ok(WorkspaceView {
            workspace_id: workspace.id,
            workspace_name: workspace.name,
            format_version: workspace.format_version,
            collections,
            requests,
        })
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
            let collection = self.read_collection_structure(&collection_id)?;
            if tree_contains_request(&collection.nodes, request_id) {
                let definition = self.read_request_file(&collection_id, request_id)?;
                return Ok((collection_id, definition));
            }
        }
        Err(AppError::request_not_found())
    }
}

/// Removes one node from a collection tree, returning it. Recursively searches folders.
fn remove_node_from_tree(
    nodes: &mut Vec<CollectionNode>,
    node_kind: &str,
    node_id: &str,
) -> Option<CollectionNode> {
    let position = nodes.iter().position(|node| match (node, node_kind) {
        (CollectionNode::Folder { id, .. }, "folder") => id == node_id,
        (CollectionNode::Request { request_id }, "request") => request_id == node_id,
        _ => false,
    });
    if let Some(index) = position {
        return Some(nodes.remove(index));
    }
    for node in nodes.iter_mut() {
        if let CollectionNode::Folder { children, .. } = node {
            if let Some(removed) = remove_node_from_tree(children, node_kind, node_id) {
                return Some(removed);
            }
        }
    }
    None
}

#[allow(clippy::ptr_arg)]
fn find_folder_children_mut<'a>(
    nodes: &'a mut Vec<CollectionNode>,
    folder_id: &str,
) -> Option<&'a mut Vec<CollectionNode>> {
    for node in nodes.iter_mut() {
        if let CollectionNode::Folder { id, children, .. } = node {
            if id == folder_id {
                return Some(children);
            }
            if let Some(found) = find_folder_children_mut(children, folder_id) {
                return Some(found);
            }
        }
    }
    None
}

fn insert_node_into_parent(
    nodes: &mut Vec<CollectionNode>,
    parent_folder_id: Option<&str>,
    index: usize,
    node: CollectionNode,
) -> Result<(), AppError> {
    let target = match parent_folder_id {
        None => nodes,
        Some(folder_id) => match find_folder_children_mut(nodes, folder_id) {
            Some(children) => children,
            None => return Err(AppError::folder_not_found()),
        },
    };
    if index > target.len() {
        return Err(AppError::validation(
            "Tree move validation failed",
            vec![FieldIssue::new(
                "targetIndex",
                "targetIndex is out of bounds",
            )],
        ));
    }
    target.insert(index, node);
    Ok(())
}

impl FileWorkspaceRepository {
    fn remove_collection_dir(&self, collection_id: &str) -> Result<(), AppError> {
        match fs::remove_dir_all(self.collection_dir(collection_id)) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(AppError::storage("Failed to remove collection directory")),
        }
    }

    fn recover_create_collection(&self, collection_id: &str) -> Result<(), AppError> {
        let mut workspace = self.read_workspace_file()?;
        if workspace.collections.iter().any(|id| id == collection_id) {
            if self.read_collection(collection_id).is_ok() {
                return self.remove_journal_if_exists();
            }
            workspace.collections.retain(|id| id != collection_id);
            self.write_workspace_file_checked(&workspace)?;
            self.remove_collection_dir(collection_id)?;
            self.remove_journal_if_exists()
        } else {
            self.remove_collection_dir(collection_id)?;
            self.remove_journal_if_exists()
        }
    }

    fn recover_delete_collection(&self, collection_id: &str) -> Result<(), AppError> {
        let mut workspace = self.read_workspace_file()?;
        if workspace.collections.iter().any(|id| id == collection_id) {
            if self.read_collection(collection_id).is_ok() {
                return self.remove_journal_if_exists();
            }
            workspace.collections.retain(|id| id != collection_id);
            self.write_workspace_file_checked(&workspace)?;
            self.remove_collection_dir(collection_id)?;
            self.remove_journal_if_exists()
        } else {
            self.remove_collection_dir(collection_id)?;
            self.remove_journal_if_exists()
        }
    }

    fn recover_delete_request(
        &self,
        collection_id: &str,
        request_id: &str,
    ) -> Result<(), AppError> {
        match self.read_collection_structure(collection_id) {
            Ok(collection) => {
                if tree_contains_request(&collection.nodes, request_id) {
                    // Commit point (collection removal) never happened; keep the request file
                    // and its examples untouched.
                    return self.remove_journal_if_exists();
                }
                self.remove_request_file_for_rollback(collection_id, request_id)?;
                self.remove_request_dir_for_rollback(collection_id, request_id)?;
                self.remove_journal_if_exists()
            }
            Err(_) => {
                // Collection missing/unreadable: leave the request file untouched and let the
                // normal open path surface the collection error.
                self.remove_journal_if_exists()
            }
        }
    }
}

#[async_trait]
impl WorkspaceRepository for FileWorkspaceRepository {
    async fn open(&self) -> Result<WorkspaceView, AppError> {
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        self.build_workspace_view()
    }

    async fn load_request(&self, id: &RequestId) -> Result<RequestDefinition, AppError> {
        // Read-only path: file replacements are atomic, so reads do not take the write lock.
        let (_, definition) = self.locate_request(id.as_str())?;
        Ok(definition)
    }

    async fn save_request(&self, draft: RequestDraft) -> Result<RequestDefinition, AppError> {
        self.save_request_with_placement(draft, None).await
    }

    async fn save_request_with_placement(
        &self,
        draft: RequestDraft,
        placement: Option<RequestPlacement>,
    ) -> Result<RequestDefinition, AppError> {
        let _guard = self.lock()?;
        self.prepare_workspace()?;

        match &draft.id {
            Some(id) => {
                if placement.is_some() {
                    return Err(AppError::validation(
                        "Request validation failed",
                        vec![FieldIssue::new(
                            "placement",
                            "placement is only allowed when creating a new request",
                        )],
                    ));
                }
                let request_id = id.as_str().to_owned();
                let (collection_id, existing) = self.locate_request(&request_id)?;
                let expected = draft.base_revision.as_deref();
                if expected != Some(existing.revision.as_str()) {
                    return Err(AppError::conflict(&existing.revision));
                }
                let revision = self.ids.next_id("rev");
                let file = RequestFile::from_draft(request_id.clone(), revision.clone(), &draft);
                self.write_yaml_checked(&self.request_path(&collection_id, &request_id), &file)?;
                Ok(definition_from_file(request_id, revision, file))
            }
            None => {
                let workspace = self.read_workspace_file()?;
                let (collection_id, parent_folder_id, index) = if let Some(placement) = placement {
                    if !workspace
                        .collections
                        .iter()
                        .any(|id| id == &placement.collection_id)
                    {
                        return Err(AppError::collection_not_found());
                    }
                    if let Some(parent) = placement.parent_folder_id.as_deref() {
                        if !is_safe_folder_id(parent) {
                            return Err(AppError::validation(
                                "Request placement validation failed",
                                vec![FieldIssue::new(
                                    "placement.parentFolderId",
                                    "Invalid folder identifier",
                                )],
                            ));
                        }
                    }
                    let collection = self.read_collection(&placement.collection_id)?;
                    Self::check_collection_revision(&collection, &placement.base_revision)?;
                    if let Some(parent) = placement.parent_folder_id.as_deref() {
                        if find_folder(&collection.nodes, parent).is_none() {
                            return Err(AppError::folder_not_found());
                        }
                    }
                    (
                        placement.collection_id,
                        placement.parent_folder_id,
                        placement.index,
                    )
                } else {
                    let collection_id = workspace
                        .collections
                        .first()
                        .cloned()
                        .unwrap_or_else(|| DEFAULT_COLLECTION_ID.to_owned());
                    (collection_id, None, None)
                };
                let mut collection = self.read_collection(&collection_id)?;
                let sibling_len = match parent_folder_id.as_deref() {
                    None => collection.nodes.len(),
                    Some(parent) => match find_folder(&collection.nodes, parent) {
                        Some(CollectionNode::Folder { children, .. }) => children.len(),
                        _ => return Err(AppError::folder_not_found()),
                    },
                };
                let insert_index = match index {
                    None => sibling_len,
                    Some(index) if index <= sibling_len => index,
                    Some(_) => {
                        return Err(AppError::validation(
                            "Request placement validation failed",
                            vec![FieldIssue::new(
                                "placement.index",
                                "index is out of bounds for the target folder",
                            )],
                        ))
                    }
                };
                if count_collection_nodes(&collection.nodes)
                    >= apix_core::domain::limits::MAX_COLLECTION_NODES
                {
                    return Err(AppError::validation(
                        "Request placement validation failed",
                        vec![FieldIssue::new(
                            "placement",
                            "A collection may contain at most 5000 nodes",
                        )],
                    ));
                }
                let request_id = self.ids.next_id("req");
                let revision = self.ids.next_id("rev");
                let file = RequestFile::from_draft(request_id.clone(), revision.clone(), &draft);
                let record = PendingTransaction::create_request(&collection_id, &request_id);
                self.write_journal(&record)?;
                let request_path = self.request_path(&collection_id, &request_id);
                let collection_name = collection.name.clone();
                let write_result = (|| -> Result<(), AppError> {
                    fs::create_dir_all(self.collection_dir(&collection_id).join("requests"))
                        .map_err(|_| AppError::storage("Failed to create request directory"))?;
                    self.write_yaml_checked(&request_path, &file)?;
                    match parent_folder_id.as_deref() {
                        None => collection.nodes.insert(
                            insert_index,
                            CollectionNode::Request {
                                request_id: request_id.clone(),
                            },
                        ),
                        Some(parent) => {
                            let children = find_folder_children_mut(&mut collection.nodes, parent)
                                .ok_or_else(AppError::folder_not_found)?;
                            children.insert(
                                insert_index,
                                CollectionNode::Request {
                                    request_id: request_id.clone(),
                                },
                            );
                        }
                    }
                    self.write_collection_nodes(
                        &collection_id,
                        &collection_name,
                        &collection.nodes,
                    )?;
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

    async fn delete_request(&self, id: &RequestId) -> Result<WorkspaceView, AppError> {
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let request_id = id.as_str().to_owned();
        let (collection_id, _) = self.locate_request(&request_id)?;
        let mut collection = self.read_collection(&collection_id)?;
        let record = PendingTransaction::delete_request(&collection_id, &request_id);
        self.write_journal(&record)?;
        remove_node_from_tree(&mut collection.nodes, "request", &request_id)
            .ok_or_else(AppError::request_not_found)?;
        let collection_name = collection.name.clone();
        if let Err(error) =
            self.write_collection_nodes(&collection_id, &collection_name, &collection.nodes)
        {
            // Commit point (collection removal) failed: the request file must stay untouched.
            let _ = self.remove_journal_if_exists();
            return Err(error);
        }
        // Commit point succeeded: delete the request file and its example directory. Failure of
        // either keeps the journal so the next open retries deletion idempotently.
        if remove_file_if_exists(&self.request_path(&collection_id, &request_id)).is_err() {
            return Err(AppError::storage("Failed to delete request file"));
        }
        if self
            .remove_request_dir_for_rollback(&collection_id, &request_id)
            .is_err()
        {
            return Err(AppError::storage(
                "Failed to delete request example directory",
            ));
        }
        self.remove_journal_if_exists()?;
        self.build_workspace_view()
    }

    async fn create_collection(&self, name: String) -> Result<WorkspaceView, AppError> {
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let mut workspace = self.read_workspace_file()?;
        let collection_id = self.ids.next_id("col");
        let record = PendingTransaction::create_collection(&collection_id);
        self.write_journal(&record)?;
        let write_result = (|| -> Result<(), AppError> {
            fs::create_dir_all(self.collection_dir(&collection_id).join("requests"))
                .map_err(|_| AppError::storage("Failed to create collection directory"))?;
            self.write_collection_nodes(&collection_id, &name, &[])?;
            workspace.collections.push(collection_id.clone());
            self.write_workspace_file_checked(&workspace)
        })();
        match write_result {
            Ok(()) => {
                let _ = self.remove_journal_if_exists();
                self.build_workspace_view()
            }
            Err(error) => {
                if self.remove_collection_dir(&collection_id).is_ok() {
                    let _ = self.remove_journal_if_exists();
                }
                Err(error)
            }
        }
    }

    async fn update_collection(
        &self,
        collection_id: &str,
        name: String,
        base_revision: Option<String>,
    ) -> Result<WorkspaceView, AppError> {
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let workspace = self.read_workspace_file()?;
        if !workspace.collections.iter().any(|id| id == collection_id) {
            return Err(AppError::collection_not_found());
        }
        let collection = self.read_collection(collection_id)?;
        Self::check_collection_revision(&collection, &base_revision)?;
        self.write_collection_nodes(collection_id, &name, &collection.nodes)?;
        self.build_workspace_view()
    }

    async fn delete_collection(&self, collection_id: &str) -> Result<WorkspaceView, AppError> {
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let mut workspace = self.read_workspace_file()?;
        if !workspace.collections.iter().any(|id| id == collection_id) {
            return Err(AppError::collection_not_found());
        }
        let collection = self.read_collection(collection_id)?;
        if !collection.nodes.is_empty() {
            return Err(AppError::validation(
                "Collection delete validation failed",
                vec![FieldIssue::new(
                    "collectionId",
                    "Only empty collections can be deleted",
                )],
            ));
        }
        if workspace.collections.len() <= 1 {
            return Err(AppError::validation(
                "Collection delete validation failed",
                vec![FieldIssue::new(
                    "collectionId",
                    "The workspace must keep at least one collection",
                )],
            ));
        }
        let record = PendingTransaction::delete_collection(collection_id);
        self.write_journal(&record)?;
        workspace.collections.retain(|id| id != collection_id);
        if let Err(error) = self.write_workspace_file_checked(&workspace) {
            let _ = self.remove_journal_if_exists();
            return Err(error);
        }
        if self.remove_collection_dir(collection_id).is_err() {
            return Err(AppError::storage("Failed to delete collection directory"));
        }
        self.remove_journal_if_exists()?;
        self.build_workspace_view()
    }

    async fn create_folder(
        &self,
        collection_id: &str,
        parent_folder_id: Option<String>,
        name: String,
        base_revision: Option<String>,
    ) -> Result<WorkspaceView, AppError> {
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let workspace = self.read_workspace_file()?;
        if !workspace.collections.iter().any(|id| id == collection_id) {
            return Err(AppError::collection_not_found());
        }
        let mut collection = self.read_collection(collection_id)?;
        Self::check_collection_revision(&collection, &base_revision)?;
        let parent_depth = match parent_folder_id.as_deref() {
            None => 1,
            Some(parent) => match find_folder(&collection.nodes, parent) {
                Some(_) => {
                    parent_folder_depth(&collection.nodes, parent)
                        .ok_or_else(AppError::folder_not_found)?
                        + 2
                }
                None => return Err(AppError::folder_not_found()),
            },
        };
        if parent_depth > apix_core::domain::limits::MAX_FOLDER_DEPTH {
            return Err(AppError::validation(
                "Folder validation failed",
                vec![FieldIssue::new(
                    "parentFolderId",
                    "Folder nesting depth must not exceed 8",
                )],
            ));
        }
        if count_collection_nodes(&collection.nodes)
            >= apix_core::domain::limits::MAX_COLLECTION_NODES
        {
            return Err(AppError::validation(
                "Folder validation failed",
                vec![FieldIssue::new(
                    "nodes",
                    "A collection may contain at most 5000 nodes",
                )],
            ));
        }
        let folder_id = self.ids.next_id("fld");
        let folder = CollectionNode::Folder {
            id: folder_id,
            name,
            children: Vec::new(),
        };
        match parent_folder_id.as_deref() {
            None => collection.nodes.push(folder),
            Some(parent) => find_folder_children_mut(&mut collection.nodes, parent)
                .ok_or_else(AppError::folder_not_found)?
                .push(folder),
        }
        let issues = validate_collection_tree(&collection.nodes);
        if !issues.is_empty() {
            return Err(AppError::validation("Folder validation failed", issues));
        }
        self.write_collection_nodes(collection_id, &collection.name, &collection.nodes)?;
        self.build_workspace_view()
    }

    async fn update_folder(
        &self,
        collection_id: &str,
        folder_id: &str,
        name: String,
        base_revision: Option<String>,
    ) -> Result<WorkspaceView, AppError> {
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let workspace = self.read_workspace_file()?;
        if !workspace.collections.iter().any(|id| id == collection_id) {
            return Err(AppError::collection_not_found());
        }
        let mut collection = self.read_collection(collection_id)?;
        Self::check_collection_revision(&collection, &base_revision)?;
        rename_folder_in_tree(&mut collection.nodes, folder_id, &name)
            .ok_or_else(AppError::folder_not_found)?;
        self.write_collection_nodes(collection_id, &collection.name, &collection.nodes)?;
        self.build_workspace_view()
    }

    async fn delete_folder(
        &self,
        collection_id: &str,
        folder_id: &str,
        base_revision: Option<String>,
    ) -> Result<WorkspaceView, AppError> {
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let workspace = self.read_workspace_file()?;
        if !workspace.collections.iter().any(|id| id == collection_id) {
            return Err(AppError::collection_not_found());
        }
        let mut collection = self.read_collection(collection_id)?;
        Self::check_collection_revision(&collection, &base_revision)?;
        match find_folder(&collection.nodes, folder_id) {
            None => return Err(AppError::folder_not_found()),
            Some(CollectionNode::Folder { children, .. }) if !children.is_empty() => {
                return Err(AppError::validation(
                    "Folder delete validation failed",
                    vec![FieldIssue::new(
                        "folderId",
                        "Only empty folders can be deleted",
                    )],
                ))
            }
            Some(_) => {}
        }
        remove_node_from_tree(&mut collection.nodes, "folder", folder_id)
            .ok_or_else(AppError::folder_not_found)?;
        self.write_collection_nodes(collection_id, &collection.name, &collection.nodes)?;
        self.build_workspace_view()
    }

    async fn move_tree_node(
        &self,
        collection_id: &str,
        node_kind: &str,
        node_id: &str,
        target_parent_folder_id: Option<String>,
        target_index: usize,
        base_revision: Option<String>,
    ) -> Result<WorkspaceView, AppError> {
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let workspace = self.read_workspace_file()?;
        if !workspace.collections.iter().any(|id| id == collection_id) {
            return Err(AppError::collection_not_found());
        }
        let mut collection = self.read_collection(collection_id)?;
        Self::check_collection_revision(&collection, &base_revision)?;
        if let Some(parent) = target_parent_folder_id.as_deref() {
            if find_folder(&collection.nodes, parent).is_none() {
                return Err(AppError::folder_not_found());
            }
        }
        match node_kind {
            "folder" => {
                let Some(CollectionNode::Folder { children, .. }) =
                    find_folder(&collection.nodes, node_id)
                else {
                    return Err(AppError::folder_not_found());
                };
                if let Some(target_parent) = target_parent_folder_id.as_deref() {
                    if target_parent == node_id || find_folder(children, target_parent).is_some() {
                        return Err(AppError::validation(
                            "Tree move validation failed",
                            vec![FieldIssue::new(
                                "targetParentFolderId",
                                "A folder cannot be moved into itself or its descendant",
                            )],
                        ));
                    }
                }
            }
            "request" => {
                if !tree_contains_request(&collection.nodes, node_id) {
                    return Err(AppError::request_not_found());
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
        let node =
            remove_node_from_tree(&mut collection.nodes, node_kind, node_id).ok_or_else(|| {
                if node_kind == "folder" {
                    AppError::folder_not_found()
                } else {
                    AppError::request_not_found()
                }
            })?;
        let target_parent_depth = match target_parent_folder_id.as_deref() {
            None => 0,
            Some(parent) => {
                parent_folder_depth(&collection.nodes, parent)
                    .ok_or_else(AppError::folder_not_found)?
                    + 1
            }
        };
        if node_kind == "folder"
            && target_parent_depth + subtree_folder_height(&node)
                > apix_core::domain::limits::MAX_FOLDER_DEPTH
        {
            return Err(AppError::validation(
                "Tree move validation failed",
                vec![FieldIssue::new(
                    "targetParentFolderId",
                    "Folder nesting depth must not exceed 8",
                )],
            ));
        }
        insert_node_into_parent(
            &mut collection.nodes,
            target_parent_folder_id.as_deref(),
            target_index,
            node,
        )?;
        let issues = validate_collection_tree(&collection.nodes);
        if !issues.is_empty() {
            return Err(AppError::validation("Tree move validation failed", issues));
        }
        self.write_collection_nodes(collection_id, &collection.name, &collection.nodes)?;
        self.build_workspace_view()
    }

    async fn list_environments(&self) -> Result<EnvironmentList, AppError> {
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let (_, list) = self.read_environment_list()?;
        Ok(list)
    }

    async fn create_environment(&self, name: String) -> Result<EnvironmentList, AppError> {
        let issues = validate_new_environment(&name);
        if !issues.is_empty() {
            return Err(AppError::validation(
                "Environment validation failed",
                issues,
            ));
        }
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let mut workspace = self.read_workspace_file()?;
        let environment_id = self.ids.next_id("env");
        let environment = Environment {
            id: EnvironmentId(environment_id.clone()),
            name,
            revision: self.ids.next_id("rev"),
            variables: Vec::new(),
        };
        let file = EnvironmentFile::from_environment(&environment);
        let record = PendingTransaction::create_environment(&environment_id);
        self.write_journal(&record)?;
        let env_path = self.environment_path(&environment_id);
        let write_result = (|| -> Result<(), AppError> {
            fs::create_dir_all(self.environments_dir())
                .map_err(|_| AppError::storage("Failed to create environment directory"))?;
            self.write_yaml_checked(&env_path, &file)?;
            workspace.environments.push(environment_id.clone());
            workspace.active_environment = Some(environment_id.clone());
            workspace.environments_field_present = true;
            self.write_workspace_file_checked(&workspace)
        })();
        match write_result {
            Ok(()) => {
                // apix.yaml now references the environment: the create committed.
                let _ = self.remove_journal_if_exists();
                self.environment_list_from_workspace(&workspace)
            }
            Err(error) => {
                // Roll back the uncommitted environment file; keep the journal if removal fails.
                if remove_env_file_for_rollback(&env_path).is_ok() {
                    let _ = self.remove_journal_if_exists();
                }
                Err(error)
            }
        }
    }

    async fn update_environment(
        &self,
        draft: EnvironmentDraft,
    ) -> Result<EnvironmentList, AppError> {
        let issues = validate_environment_draft(&draft);
        if !issues.is_empty() {
            return Err(AppError::validation(
                "Environment validation failed",
                issues,
            ));
        }
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let (workspace, _) = self.read_environment_list()?;
        if !workspace
            .environments
            .iter()
            .any(|id| id == draft.id.as_str())
        {
            return Err(AppError::environment_not_found());
        }
        let current = self.read_environment_file(draft.id.as_str())?;
        let expected = draft.base_revision.as_deref();
        if expected != Some(current.revision.as_str()) {
            return Err(AppError::environment_conflict(&current.revision));
        }
        let updated = Environment {
            id: draft.id,
            name: draft.name,
            revision: self.ids.next_id("rev"),
            variables: draft.variables,
        };
        let file = EnvironmentFile::from_environment(&updated);
        self.write_yaml_checked(&self.environment_path(updated.id.as_str()), &file)?;
        self.environment_list_from_workspace(&workspace)
    }

    async fn delete_environment(&self, id: &EnvironmentId) -> Result<EnvironmentList, AppError> {
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let mut workspace = self.read_workspace_file()?;
        if !workspace
            .environments
            .iter()
            .any(|item| item == id.as_str())
        {
            return Err(AppError::environment_not_found());
        }
        // Ensure the stored environment file is valid before removing anything.
        self.read_environment_file(id.as_str())?;
        let record = PendingTransaction::delete_environment(id.as_str());
        self.write_journal(&record)?;
        workspace.environments.retain(|item| item != id.as_str());
        if workspace.active_environment.as_deref() == Some(id.as_str()) {
            // Fallback rule: first remaining environment in order, or null when none remain.
            workspace.active_environment = workspace.environments.first().cloned();
        }
        workspace.environments_field_present = true;
        if let Err(error) = self.write_workspace_file_checked(&workspace) {
            let _ = self.remove_journal_if_exists();
            return Err(error);
        }
        if remove_env_file_for_rollback(&self.environment_path(id.as_str())).is_err() {
            // apix.yaml no longer references this file: keep the recovery record so the next
            // open retries removing the orphan file.
            return Err(AppError::storage("Failed to delete environment file"));
        }
        let _ = self.remove_journal_if_exists();
        self.environment_list_from_workspace(&workspace)
    }

    async fn set_active_environment(
        &self,
        id: &EnvironmentId,
    ) -> Result<EnvironmentList, AppError> {
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let mut workspace = self.read_workspace_file()?;
        if !workspace
            .environments
            .iter()
            .any(|item| item == id.as_str())
        {
            return Err(AppError::environment_not_found());
        }
        self.read_environment_file(id.as_str())?;
        workspace.active_environment = Some(id.as_str().to_owned());
        workspace.environments_field_present = true;
        self.write_workspace_file_checked(&workspace)?;
        self.environment_list_from_workspace(&workspace)
    }

    async fn active_environment_variables(&self) -> Result<Vec<EnvironmentVariable>, AppError> {
        if !self.workspace_path().exists() {
            return Ok(Vec::new());
        }
        let workspace = self.read_workspace_file()?;
        let Some(active) = workspace.active_environment else {
            return Ok(Vec::new());
        };
        if !workspace.environments.iter().any(|id| id == &active) {
            return Err(AppError::storage(
                "Workspace active environment reference is invalid",
            ));
        }
        let environment = self.read_environment_file(&active)?;
        Ok(environment.variables)
    }

    async fn load_environment(&self, id: &EnvironmentId) -> Result<Environment, AppError> {
        if !is_safe_environment_id(id.as_str()) {
            return Err(AppError::validation(
                "Invalid environment id",
                vec![apix_core::domain::FieldIssue::new(
                    "environmentId",
                    "Invalid environment identifier",
                )],
            ));
        }
        if !self.workspace_path().exists() {
            return Err(AppError::environment_not_found());
        }
        let workspace = self.read_workspace_file()?;
        if !workspace
            .environments
            .iter()
            .any(|item| item == id.as_str())
        {
            return Err(AppError::environment_not_found());
        }
        self.read_environment_file(id.as_str())
    }

    async fn list_auth_configs(&self) -> Result<Vec<AuthConfig>, AppError> {
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let workspace = self.read_workspace_file()?;
        self.read_auth_config_list(&workspace)
    }

    async fn load_auth_config(&self, id: &AuthId) -> Result<AuthConfig, AppError> {
        if !is_safe_auth_id(id.as_str()) {
            return Err(AppError::validation(
                "Invalid authentication id",
                vec![apix_core::domain::FieldIssue::new(
                    "authId",
                    "Invalid authentication identifier",
                )],
            ));
        }
        if !self.workspace_path().exists() {
            return Err(AppError::auth_not_found());
        }
        let workspace = self.read_workspace_file()?;
        if !workspace
            .auth_configs
            .iter()
            .any(|item| item == id.as_str())
        {
            return Err(AppError::auth_not_found());
        }
        self.read_auth_config_file(id.as_str())
    }

    async fn create_auth_config(&self, create: AuthConfigCreate) -> Result<AuthConfig, AppError> {
        let issues = validate_auth_config_create(&create);
        if !issues.is_empty() {
            return Err(AppError::validation(
                "Authentication validation failed",
                issues,
            ));
        }
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let auth_id = AuthId(self.ids.next_id("auth"));
        if !is_safe_auth_id(auth_id.as_str()) {
            return Err(AppError::storage("Generated authentication id is invalid"));
        }
        let revision = self.ids.next_id("rev");
        let config = build_auth_config(auth_id.clone(), create.name, revision, &create.spec)
            .map_err(|issues| AppError::validation("Authentication validation failed", issues))?;
        let file = AuthConfigFile::from_config(&config);
        let mut workspace = self.read_workspace_file()?;
        let record = PendingTransaction::create_auth_config(auth_id.as_str());
        self.write_journal(&record)?;
        let path = self.auth_config_path(auth_id.as_str());
        let write_result = (|| -> Result<(), AppError> {
            fs::create_dir_all(self.auth_configs_dir())
                .map_err(|_| AppError::storage("Failed to create authentication directory"))?;
            self.write_yaml_checked(&path, &file)?;
            workspace.auth_configs.push(auth_id.as_str().to_owned());
            workspace.auth_configs_field_present = true;
            self.write_workspace_file_checked(&workspace)
        })();
        match write_result {
            Ok(()) => {
                // apix.yaml now references the auth config: the create committed.
                let _ = self.remove_journal_if_exists();
                Ok(config)
            }
            Err(error) => {
                // Roll back the uncommitted auth file; keep the journal if removal fails.
                if remove_auth_file_for_rollback(&path).is_ok() {
                    let _ = self.remove_journal_if_exists();
                }
                Err(error)
            }
        }
    }

    async fn update_auth_config(&self, draft: AuthConfigDraft) -> Result<AuthConfig, AppError> {
        let issues = validate_auth_config_draft(&draft);
        if !issues.is_empty() {
            return Err(AppError::validation(
                "Authentication validation failed",
                issues,
            ));
        }
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let workspace = self.read_workspace_file()?;
        if !workspace
            .auth_configs
            .iter()
            .any(|item| item == draft.id.as_str())
        {
            return Err(AppError::auth_not_found());
        }
        let current = self.read_auth_config_file(draft.id.as_str())?;
        let expected = draft.base_revision.as_deref();
        if expected != Some(current.revision.as_str()) {
            return Err(AppError::auth_conflict(&current.revision));
        }
        if current.auth_type() != draft.spec.auth_type {
            return Err(AppError::validation(
                "Authentication validation failed",
                vec![apix_core::domain::FieldIssue::new(
                    "type",
                    "Authentication type cannot be changed",
                )],
            ));
        }
        let revision = self.ids.next_id("rev");
        let updated = build_auth_config(draft.id, draft.name, revision, &draft.spec)
            .map_err(|issues| AppError::validation("Authentication validation failed", issues))?;
        let file = AuthConfigFile::from_config(&updated);
        self.write_yaml_checked(&self.auth_config_path(updated.id.as_str()), &file)?;
        Ok(updated)
    }

    async fn delete_auth_config(&self, id: &AuthId) -> Result<AuthConfig, AppError> {
        if !is_safe_auth_id(id.as_str()) {
            return Err(AppError::validation(
                "Invalid authentication id",
                vec![apix_core::domain::FieldIssue::new(
                    "authId",
                    "Invalid authentication identifier",
                )],
            ));
        }
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let mut workspace = self.read_workspace_file()?;
        if !workspace
            .auth_configs
            .iter()
            .any(|item| item == id.as_str())
        {
            return Err(AppError::auth_not_found());
        }
        let config = self.read_auth_config_file(id.as_str())?;
        let record = PendingTransaction::delete_auth_config(id.as_str());
        self.write_journal(&record)?;
        workspace.auth_configs.retain(|item| item != id.as_str());
        workspace.auth_configs_field_present = true;
        if let Err(error) = self.write_workspace_file_checked(&workspace) {
            let _ = self.remove_journal_if_exists();
            return Err(error);
        }
        if remove_auth_file_for_rollback(&self.auth_config_path(id.as_str())).is_err() {
            // apix.yaml no longer references this file: keep the recovery record so the next
            // open retries removing the orphan file.
            return Err(AppError::storage(
                "Failed to delete authentication configuration file",
            ));
        }
        let _ = self.remove_journal_if_exists();
        Ok(config)
    }

    async fn load_secret_cleanup(&self) -> Result<SecretCleanupRecord, AppError> {
        let raw = match fs::read_to_string(self.secret_cleanup_path()) {
            Ok(raw) => raw,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(SecretCleanupRecord::default());
            }
            Err(_) => {
                return Err(AppError::storage("Failed to read keychain cleanup record"));
            }
        };
        let file: SecretCleanupFile = serde_json::from_str(&raw)
            .map_err(|_| AppError::storage("Keychain cleanup record is invalid"))?;
        if file.version != CLEANUP_RECORD_VERSION
            || file
                .prefixes
                .iter()
                .any(|prefix| !secret_account_prefix_is_valid(prefix))
            || file
                .accounts
                .iter()
                .any(|account| !is_safe_secret_account(account))
        {
            return Err(AppError::storage("Keychain cleanup record is invalid"));
        }
        let mut seen_prefixes = std::collections::BTreeSet::new();
        if file
            .prefixes
            .iter()
            .any(|prefix| !seen_prefixes.insert(prefix.as_str()))
        {
            return Err(AppError::storage("Keychain cleanup record is invalid"));
        }
        let mut seen_accounts = std::collections::BTreeSet::new();
        if file
            .accounts
            .iter()
            .any(|account| !seen_accounts.insert(account.as_str()))
        {
            return Err(AppError::storage("Keychain cleanup record is invalid"));
        }
        Ok(SecretCleanupRecord {
            prefixes: file.prefixes,
            accounts: file.accounts,
        })
    }

    async fn save_secret_cleanup(&self, record: &SecretCleanupRecord) -> Result<(), AppError> {
        if record
            .prefixes
            .iter()
            .any(|prefix| !secret_account_prefix_is_valid(prefix))
            || record
                .accounts
                .iter()
                .any(|account| !is_safe_secret_account(account))
        {
            return Err(AppError::storage("Keychain cleanup record is invalid"));
        }
        let _guard = self.lock()?;
        if record.is_empty() {
            return remove_file_if_exists(&self.secret_cleanup_path())
                .map_err(|_| AppError::storage("Failed to clear keychain cleanup record"));
        }
        let file = SecretCleanupFile {
            version: CLEANUP_RECORD_VERSION,
            prefixes: record.prefixes.clone(),
            accounts: record.accounts.clone(),
        };
        let bytes = serde_json::to_vec_pretty(&file)
            .map_err(|_| AppError::storage("Failed to encode keychain cleanup record"))?;
        atomic_write(&self.secret_cleanup_path(), &bytes)
    }

    async fn list_examples(&self, request_id: &RequestId) -> Result<SavedExampleList, AppError> {
        let request_id = request_id.as_str().to_owned();
        let (collection_id, _) = self.locate_request(&request_id)?;
        let examples = self.read_example_summaries(&collection_id, &request_id)?;
        Ok(SavedExampleList {
            request_id,
            examples,
        })
    }

    async fn load_example(
        &self,
        request_id: &RequestId,
        example_id: &str,
    ) -> Result<SavedExample, AppError> {
        if !is_safe_example_id(example_id) {
            return Err(AppError::validation(
                "Invalid example id",
                vec![FieldIssue::new(
                    "exampleId",
                    "Example id must be ex- followed by 32 lowercase hexadecimal characters",
                )],
            ));
        }
        let request_id = request_id.as_str().to_owned();
        let (collection_id, _) = self.locate_request(&request_id)?;
        self.read_example_file(&collection_id, &request_id, example_id)
    }

    async fn save_example(&self, mut draft: SavedExampleDraft) -> Result<SavedExample, AppError> {
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        if !is_safe_local_id(&draft.request_id) || !draft.request_id.starts_with("req-") {
            return Err(AppError::validation(
                "Invalid request id",
                vec![FieldIssue::new("requestId", "Invalid request identifier")],
            ));
        }
        let (collection_id, _) = self.locate_request(&draft.request_id)?;
        let name = normalize_example_name(&draft.name).map_err(|issue| {
            AppError::validation("Saved example validation failed", vec![issue])
        })?;
        draft.name = name;
        draft.request.method = normalize_method(&draft.request.method);
        let request_issues = validate_saved_example_request_storage(&draft.request);
        if !request_issues.is_empty() {
            return Err(AppError::validation(
                "Saved example validation failed",
                request_issues,
            ));
        }
        if let Some(id) = &draft.id {
            if !is_safe_example_id(id) {
                return Err(AppError::validation(
                    "Saved example validation failed",
                    vec![FieldIssue::new(
                        "id",
                        "Example id must be ex- followed by 32 lowercase hexadecimal characters",
                    )],
                ));
            }
        }
        let response = match draft.response.take() {
            Some(mut response) => {
                let issues = validate_saved_example_response(&response);
                if !issues.is_empty() {
                    return Err(AppError::validation(
                        "Saved example validation failed",
                        issues,
                    ));
                }
                redact_saved_response_headers(&mut response);
                Some(response)
            }
            None => None,
        };
        match draft.id {
            None => {
                if draft.base_revision.is_some() {
                    return Err(AppError::example_conflict(None));
                }
                let existing = self.read_example_summaries(&collection_id, &draft.request_id)?;
                if existing.len() >= apix_core::domain::limits::MAX_EXAMPLES_PER_REQUEST {
                    return Err(AppError::validation(
                        "Saved example validation failed",
                        vec![FieldIssue::new(
                            "examples",
                            "A request may have at most 200 saved examples",
                        )],
                    ));
                }
                let next_order = existing
                    .iter()
                    .map(|summary| summary.order)
                    .max()
                    .unwrap_or(0)
                    .checked_add(1)
                    .ok_or_else(|| {
                        AppError::validation(
                            "Saved example validation failed",
                            vec![FieldIssue::new(
                                "order",
                                "Saved example order limit reached",
                            )],
                        )
                    })?;
                let example_id = self.ids.next_id("ex");
                let revision = self.ids.next_id("rev");
                let file = SavedExampleFile::from_parts(
                    example_id.clone(),
                    draft.request_id.clone(),
                    revision.clone(),
                    next_order,
                    draft.name.clone(),
                    &draft.request,
                    response.as_ref(),
                );
                let examples_dir = self.examples_dir_path(&collection_id, &draft.request_id);
                let existed_before = examples_dir.exists();
                let write_result = (|| -> Result<(), AppError> {
                    fs::create_dir_all(&examples_dir)
                        .map_err(|_| AppError::storage("Failed to create examples directory"))?;
                    self.write_yaml_checked(
                        &self.example_file_path(&collection_id, &draft.request_id, &example_id),
                        &file,
                    )
                })();
                if let Err(error) = write_result {
                    if !existed_before {
                        let _ = fs::remove_dir(&examples_dir);
                    }
                    return Err(error);
                }
                Ok(SavedExample {
                    id: example_id,
                    request_id: draft.request_id,
                    revision,
                    order: next_order,
                    name: draft.name,
                    request: draft.request,
                    response,
                })
            }
            Some(example_id) => {
                let existing =
                    match self.read_example_file(&collection_id, &draft.request_id, &example_id) {
                        Ok(existing) => existing,
                        Err(error) if error.code == error_codes::EXAMPLE_NOT_FOUND => {
                            if self
                                .example_exists_for_another_request(&draft.request_id, &example_id)
                            {
                                return Err(AppError::validation(
                                    "Saved example validation failed",
                                    vec![FieldIssue::new(
                                        "requestId",
                                        "requestId cannot be changed when updating a saved example",
                                    )],
                                ));
                            }
                            return Err(error);
                        }
                        Err(error) => return Err(error),
                    };
                let base_ok = draft
                    .base_revision
                    .as_deref()
                    .is_some_and(|revision| !revision.is_empty() && revision == existing.revision);
                if !base_ok {
                    return Err(AppError::example_conflict(Some(&existing.revision)));
                }
                let revision = self.ids.next_id("rev");
                let order = existing.order;
                let file = SavedExampleFile::from_parts(
                    example_id.clone(),
                    draft.request_id.clone(),
                    revision.clone(),
                    order,
                    draft.name.clone(),
                    &draft.request,
                    response.as_ref(),
                );
                self.write_yaml_checked(
                    &self.example_file_path(&collection_id, &draft.request_id, &example_id),
                    &file,
                )?;
                Ok(SavedExample {
                    id: example_id,
                    request_id: draft.request_id,
                    revision,
                    order,
                    name: draft.name,
                    request: draft.request,
                    response,
                })
            }
        }
    }

    async fn delete_example(
        &self,
        request_id: &RequestId,
        example_id: &str,
    ) -> Result<SavedExampleList, AppError> {
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        if !is_safe_example_id(example_id) {
            return Err(AppError::validation(
                "Invalid example id",
                vec![FieldIssue::new(
                    "exampleId",
                    "Example id must be ex- followed by 32 lowercase hexadecimal characters",
                )],
            ));
        }
        let request_id = request_id.as_str().to_owned();
        let (collection_id, _) = self.locate_request(&request_id)?;
        // Validate the target file before deleting: a corrupt file surfaces as STORAGE_ERROR
        // and is left in place for inspection.
        let _ = self.read_example_file(&collection_id, &request_id, example_id)?;
        match fs::remove_file(self.example_file_path(&collection_id, &request_id, example_id)) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(AppError::example_not_found());
            }
            Err(_) => return Err(AppError::storage("Failed to delete saved example file")),
        }
        // Best-effort cleanup of now-empty example/request directories; the request YAML is a
        // sibling file and is never touched here.
        let _ = fs::remove_dir(self.examples_dir_path(&collection_id, &request_id));
        let _ = fs::remove_dir(self.request_dir_path(&collection_id, &request_id));
        let examples = self.read_example_summaries(&collection_id, &request_id)?;
        Ok(SavedExampleList {
            request_id,
            examples,
        })
    }
}

fn rename_folder_in_tree(nodes: &mut [CollectionNode], folder_id: &str, name: &str) -> Option<()> {
    for node in nodes.iter_mut() {
        if let CollectionNode::Folder {
            id,
            name: current,
            children,
        } = node
        {
            if id == folder_id {
                *current = name.to_owned();
                return Some(());
            }
            if rename_folder_in_tree(children, folder_id, name).is_some() {
                return Some(());
            }
        }
    }
    None
}

fn validate_collection_node_names(nodes: &[CollectionNode]) -> Result<(), AppError> {
    for node in nodes {
        match node {
            CollectionNode::Request { .. } => {}
            CollectionNode::Folder { name, children, .. } => {
                let normalized = normalize_folder_name(name)
                    .map_err(|_| AppError::storage("Collection file has an invalid folder name"))?;
                if normalized != *name {
                    return Err(AppError::storage(
                        "Collection file has an invalid folder name",
                    ));
                }
                validate_collection_node_names(children)?;
            }
        }
    }
    Ok(())
}

fn definition_from_file(
    request_id: String,
    revision: String,
    file: RequestFile,
) -> RequestDefinition {
    RequestDefinition {
        id: RequestId(request_id),
        revision,
        name: file.name,
        method: normalize_method(&file.method),
        url: file.url,
        query: file.query.into_iter().map(Into::into).collect(),
        headers: file.headers.into_iter().map(Into::into).collect(),
        body_kind: file.body_kind.into(),
        body: file.body,
        form_fields: file.form_fields.into_iter().map(Into::into).collect(),
        path_params: file.path_params.into_iter().map(Into::into).collect(),
        multipart_fields: file.multipart_fields.into_iter().map(Into::into).collect(),
        body_file_name: file.body_file_name,
        graphql_variables: file.graphql_variables,
        graphql_operation_name: file.graphql_operation_name,
        hooks: RequestHooks {
            pre_request: file.pre_request_script,
            post_response: file.post_response_script,
        },
        timeout_ms: file.timeout_ms,
        auth_ref: file.auth_ref,
    }
}

fn remove_file_if_exists(path: &Path) -> std::io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn remove_auth_file_for_rollback(path: &Path) -> Result<(), AppError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(AppError::storage(
            "Failed to remove uncommitted authentication file",
        )),
    }
}

fn remove_env_file_for_rollback(path: &Path) -> Result<(), AppError> {
    remove_file_if_exists(path)
        .map_err(|_| AppError::storage("Failed to roll back environment file"))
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

    use apix_core::domain::build_secret_ref;

    use crate::ids::UuidGenerator;

    fn repository(root: &Path) -> FileWorkspaceRepository {
        FileWorkspaceRepository::new(root.to_path_buf(), Arc::new(UuidGenerator))
    }

    fn sample_draft(method: &str, url: &str) -> RequestDraft {
        RequestDraft {
            id: None,
            name: None,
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
            form_fields: vec![],
            hooks: RequestHooks {
                pre_request: Some("console.log('pre does not run')".into()),
                post_response: Some("console.log('post does not run')".into()),
            },
            timeout_ms: 12_345,
            base_revision: None,
            auth_ref: None,
            path_params: vec![],
            multipart_fields: vec![],
            body_file_name: None,
            graphql_variables: String::new(),
            graphql_operation_name: None,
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
    async fn yaml_roundtrip_preserves_form_fields_enabled_state_and_normalizes_method() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let mut draft = sample_draft("patch", "http://127.0.0.1:8787/echo");
        draft.body_kind = BodyKind::FormUrlEncoded;
        draft.body = String::new();
        draft.form_fields = vec![
            KeyValue::enabled("na me&=", "a b中文+%"),
            KeyValue {
                key: "off".into(),
                value: "skip".into(),
                enabled: false,
            },
            KeyValue::enabled("tag", "1"),
            KeyValue::enabled("tag", "2"),
        ];
        let saved = repo.save_request(draft).await.unwrap();
        assert_eq!(saved.method, "PATCH");
        assert_eq!(saved.body_kind, BodyKind::FormUrlEncoded);
        assert_eq!(saved.form_fields.len(), 4);
        assert!(!saved.form_fields[1].enabled);

        let yaml = fs::read_to_string(
            temp.path()
                .join("collections")
                .join(DEFAULT_COLLECTION_ID)
                .join("requests")
                .join(format!("{}.yaml", saved.id.0)),
        )
        .unwrap();
        assert!(yaml.contains("method: PATCH"));
        assert!(yaml.contains("bodyKind: formUrlEncoded"));
        assert!(yaml.contains("formFields:"));
        assert!(yaml.contains("enabled: false"));

        let reopened = repository(temp.path());
        let loaded = reopened.load_request(&saved.id).await.unwrap();
        assert_eq!(loaded, saved);
    }

    #[tokio::test]
    async fn legacy_request_yaml_without_form_or_body_kind_fields_defaults_to_none() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        let view = repo.open().await.unwrap();
        let summary = &view.requests[0];
        let path = temp
            .path()
            .join("collections")
            .join(DEFAULT_COLLECTION_ID)
            .join("requests")
            .join(format!("{}.yaml", summary.id.0));
        assert!(summary.method.eq_ignore_ascii_case("GET"));

        let legacy_without_form_fields = format!(
            "formatVersion: 1\nid: {}\nrevision: rev-legacy\nmethod: get\nurl: http://127.0.0.1:8787/ok\nquery: []\nheaders: []\nbodyKind: none\nbody: ''\npreRequestScript: null\npostResponseScript: null\ntimeoutMs: 30000\n",
            summary.id.0
        );
        fs::write(&path, legacy_without_form_fields).unwrap();
        let loaded = repo.load_request(&summary.id).await.unwrap();
        assert_eq!(loaded.method, "GET");
        assert_eq!(loaded.body_kind, BodyKind::None);
        assert!(loaded.form_fields.is_empty());
        assert_eq!(loaded.revision, "rev-legacy");

        let legacy_without_body_kind = format!(
            "formatVersion: 1\nid: {}\nrevision: rev-legacy-2\nmethod: get\nurl: http://127.0.0.1:8787/ok\nquery: []\nheaders: []\nbody: ''\npreRequestScript: null\npostResponseScript: null\ntimeoutMs: 30000\n",
            summary.id.0
        );
        fs::write(&path, legacy_without_body_kind).unwrap();
        let loaded = repo.load_request(&summary.id).await.unwrap();
        assert_eq!(loaded.method, "GET");
        assert_eq!(loaded.body_kind, BodyKind::None);
        assert!(loaded.form_fields.is_empty());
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
        for allowed_writes in 0..4usize {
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
            assert!(!temp
                .path()
                .join("environments")
                .join(format!("{DEFAULT_ENVIRONMENT_ID}.yaml"))
                .exists());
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

    fn env_draft(
        id: &str,
        base_revision: Option<&str>,
        name: &str,
        variables: Vec<EnvironmentVariable>,
    ) -> EnvironmentDraft {
        EnvironmentDraft {
            id: EnvironmentId(id.to_owned()),
            name: name.to_owned(),
            variables,
            base_revision: base_revision.map(str::to_owned),
        }
    }

    #[tokio::test]
    async fn workspace_initializes_default_environment_and_roundtrips_environment_crud() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();

        let default_file = temp
            .path()
            .join("environments")
            .join(format!("{DEFAULT_ENVIRONMENT_ID}.yaml"));
        assert!(default_file.exists());
        let default_yaml = fs::read_to_string(&default_file).unwrap();
        assert!(default_yaml.contains("formatVersion: 1"));
        assert!(default_yaml.contains("id: env-default"));
        assert!(default_yaml.contains("name: Default"));
        let apix = fs::read_to_string(temp.path().join("apix.yaml")).unwrap();
        assert!(apix.contains("environments:"));
        assert!(apix.contains("- env-default"));
        assert!(apix.contains("activeEnvironment: env-default"));

        let initial = repo.list_environments().await.unwrap();
        assert_eq!(initial.environments.len(), 1);
        assert_eq!(initial.environments[0].id.0, "env-default");
        assert_eq!(
            initial.active_environment_id.as_ref().unwrap().0,
            "env-default"
        );

        let invalid_name = repo.create_environment("  ".into()).await.unwrap_err();
        assert_eq!(invalid_name.code, error_codes::INVALID_INPUT);
        assert_eq!(invalid_name.field_errors[0].field, "name");

        let created = repo.create_environment("Staging".into()).await.unwrap();
        assert_eq!(created.environments.len(), 2);
        let staging = created
            .environments
            .iter()
            .find(|env| env.name == "Staging")
            .unwrap()
            .clone();
        assert!(staging.id.0.starts_with("env-"));
        assert_eq!(staging.id.0.len(), 4 + 32);
        assert_eq!(
            created.active_environment_id.as_ref().unwrap().0,
            staging.id.0
        );
        assert!(temp
            .path()
            .join("environments")
            .join(format!("{}.yaml", staging.id.0))
            .exists());
        let apix = fs::read_to_string(temp.path().join("apix.yaml")).unwrap();
        assert!(
            apix.find("- env-default").unwrap()
                < apix.find(&format!("- {}", staging.id.0)).unwrap()
        );
        assert!(apix.contains(&format!("activeEnvironment: {}", staging.id.0)));

        let invalid_key = repo
            .update_environment(env_draft(
                &staging.id.0,
                Some(&staging.revision),
                "Staging",
                vec![EnvironmentVariable::plain("bad-name", "x", true)],
            ))
            .await
            .unwrap_err();
        assert_eq!(invalid_key.code, error_codes::INVALID_INPUT);
        assert_eq!(invalid_key.field_errors[0].field, "variables[0].key");

        let vars = vec![
            EnvironmentVariable::plain("region", "eu-west", true),
            EnvironmentVariable::plain("off", "disabled-value", false),
            EnvironmentVariable::plain("dup", "one", true),
            EnvironmentVariable::plain("dup", "two", true),
        ];
        let updated = repo
            .update_environment(env_draft(
                &staging.id.0,
                Some(&staging.revision),
                "Staging EU",
                vars.clone(),
            ))
            .await
            .unwrap();
        let updated_env = updated
            .environments
            .iter()
            .find(|env| env.id == staging.id)
            .unwrap();
        assert_eq!(updated_env.name, "Staging EU");
        assert_ne!(updated_env.revision, staging.revision);
        assert_eq!(updated_env.variables, vars);
        assert_eq!(
            updated.active_environment_id.as_ref().unwrap().0,
            staging.id.0
        );
        let env_yaml = fs::read_to_string(
            temp.path()
                .join("environments")
                .join(format!("{}.yaml", staging.id.0)),
        )
        .unwrap();
        assert!(env_yaml.contains("name: Staging EU"));
        assert!(env_yaml.contains("enabled: false"));
        assert!(env_yaml.contains("dup"));

        let before_conflict = fs::read(
            temp.path()
                .join("environments")
                .join(format!("{}.yaml", staging.id.0)),
        )
        .unwrap();
        let conflict = repo
            .update_environment(env_draft(
                &staging.id.0,
                Some(&staging.revision),
                "Stale",
                vec![],
            ))
            .await
            .unwrap_err();
        assert_eq!(conflict.code, error_codes::SAVE_CONFLICT);
        assert_eq!(
            conflict.details.get("currentRevision"),
            Some(&updated_env.revision)
        );
        assert_eq!(
            fs::read(
                temp.path()
                    .join("environments")
                    .join(format!("{}.yaml", staging.id.0)),
            )
            .unwrap(),
            before_conflict
        );

        // Reopen roundtrip preserves order, duplicates and disabled rows.
        let reopened = repository(temp.path());
        let reloaded = reopened.list_environments().await.unwrap();
        assert_eq!(reloaded, updated);
        assert_eq!(reloaded.environments[1].variables, vars);

        let switched = reopened
            .set_active_environment(&EnvironmentId("env-default".into()))
            .await
            .unwrap();
        assert_eq!(
            switched.active_environment_id.as_ref().unwrap().0,
            "env-default"
        );
        let missing_set = reopened
            .set_active_environment(&EnvironmentId("env-missing".into()))
            .await
            .unwrap_err();
        assert_eq!(missing_set.code, error_codes::ENVIRONMENT_NOT_FOUND);

        let switched_back = reopened.set_active_environment(&staging.id).await.unwrap();
        assert_eq!(
            switched_back.active_environment_id.as_ref().unwrap().0,
            staging.id.0
        );
        let after_delete = reopened.delete_environment(&staging.id).await.unwrap();
        assert_eq!(after_delete.environments.len(), 1);
        assert_eq!(
            after_delete.active_environment_id.as_ref().unwrap().0,
            "env-default"
        );
        assert!(!temp
            .path()
            .join("environments")
            .join(format!("{}.yaml", staging.id.0))
            .exists());

        let after_last_delete = reopened
            .delete_environment(&EnvironmentId("env-default".into()))
            .await
            .unwrap();
        assert!(after_last_delete.environments.is_empty());
        assert!(after_last_delete.active_environment_id.is_none());
        let apix = fs::read_to_string(temp.path().join("apix.yaml")).unwrap();
        assert!(apix.contains("environments: []"));
        assert!(apix.contains("activeEnvironment: null"));

        // Explicit empty environment list must not recreate the default environment on reopen.
        let reopened_empty = repository(temp.path());
        let empty = reopened_empty.list_environments().await.unwrap();
        assert!(empty.environments.is_empty());
        assert!(empty.active_environment_id.is_none());
    }

    #[tokio::test]
    async fn legacy_workspace_without_environment_fields_initializes_default_without_touching_old_fields(
    ) {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let workspace = repo.read_workspace_file().unwrap();
        let request_id = request_files(temp.path())[0].clone();
        let request_before = fs::read(&request_id).unwrap();
        let collection_path = temp
            .path()
            .join("collections")
            .join(DEFAULT_COLLECTION_ID)
            .join("collection.yaml");
        let collection_before = fs::read(&collection_path).unwrap();

        // Simulate an old workspace: no environment fields in apix.yaml, no environments/ dir.
        fs::write(
            repo.workspace_path(),
            format!(
                "formatVersion: 1\nid: {}\nname: {}\ncollections:\n  - {}\n",
                workspace.id, workspace.name, DEFAULT_COLLECTION_ID
            ),
        )
        .unwrap();
        fs::remove_dir_all(temp.path().join("environments")).unwrap();

        let reopened = repository(temp.path());
        let view = reopened.open().await.unwrap();
        assert_eq!(view.workspace_id, workspace.id);
        assert_eq!(view.workspace_name, workspace.name);
        assert_eq!(view.collections.len(), 1);
        assert_eq!(view.requests.len(), 1);
        assert_eq!(fs::read(&request_id).unwrap(), request_before);
        assert_eq!(fs::read(&collection_path).unwrap(), collection_before);

        let list = reopened.list_environments().await.unwrap();
        assert_eq!(list.environments.len(), 1);
        assert_eq!(list.environments[0].id.0, "env-default");
        assert_eq!(list.environments[0].name, "Default");
        assert_eq!(
            list.active_environment_id.as_ref().unwrap().0,
            "env-default"
        );
        let yaml = fs::read_to_string(repo.workspace_path()).unwrap();
        assert!(yaml.contains(&workspace.id));
        assert!(yaml.contains(&workspace.name));
        assert!(yaml.contains("collections:"));
        assert!(yaml.contains("col-default"));
        assert!(yaml.contains("environments:"));
        assert!(yaml.contains("- env-default"));
        assert!(yaml.contains("activeEnvironment: env-default"));
        assert!(temp
            .path()
            .join("environments")
            .join("env-default.yaml")
            .exists());

        // A second open is idempotent: no rewrite of apix.yaml.
        let before_second_open = fs::read(repo.workspace_path()).unwrap();
        repository(temp.path()).open().await.unwrap();
        assert_eq!(fs::read(repo.workspace_path()).unwrap(), before_second_open);
    }

    #[tokio::test]
    async fn explicit_empty_environment_list_is_not_a_legacy_workspace() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        repo.delete_environment(&EnvironmentId("env-default".into()))
            .await
            .unwrap();
        let before = fs::read(repo.workspace_path()).unwrap();
        let reopened = repository(temp.path());
        let list = reopened.list_environments().await.unwrap();
        assert!(list.environments.is_empty());
        assert!(list.active_environment_id.is_none());
        assert_eq!(fs::read(repo.workspace_path()).unwrap(), before);
        assert!(!temp
            .path()
            .join("environments")
            .join("env-default.yaml")
            .exists());
    }

    #[tokio::test]
    async fn environment_create_write_failures_roll_back_without_orphans_or_journal() {
        for allowed_writes in [0usize, 1usize] {
            let temp = TempDir::new().unwrap();
            let repo = repository(temp.path());
            repo.open().await.unwrap();
            let apix_before = fs::read(repo.workspace_path()).unwrap();
            let env_files_before: Vec<PathBuf> = fs::read_dir(temp.path().join("environments"))
                .unwrap()
                .flatten()
                .map(|entry| entry.path())
                .collect();

            repo.fail_yaml_writes_after(allowed_writes);
            let error = repo.create_environment("Staging".into()).await.unwrap_err();
            assert_eq!(error.code, error_codes::STORAGE_ERROR);
            assert_eq!(fs::read(repo.workspace_path()).unwrap(), apix_before);
            let env_files_after: Vec<PathBuf> = fs::read_dir(temp.path().join("environments"))
                .unwrap()
                .flatten()
                .map(|entry| entry.path())
                .collect();
            assert_eq!(env_files_after, env_files_before);
            assert!(!repo.journal_path().exists());
            assert!(collect_app_temp_files(temp.path()).is_empty());

            let created = repo.create_environment("Staging".into()).await.unwrap();
            assert_eq!(created.environments.len(), 2);
        }
    }

    #[tokio::test]
    async fn environment_crash_recovery_handles_orphans_commits_and_dangling_refs() {
        // 1. Uncommitted create (orphan environment file + journal, not in apix): rolled back.
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let orphan_id = "env-0123456789abcdef0123456789abcdef";
        let orphan = EnvironmentFile {
            format_version: 1,
            id: orphan_id.into(),
            revision: "rev-orphan".into(),
            name: "Orphan".into(),
            variables: vec![],
        };
        fs::create_dir_all(temp.path().join("environments")).unwrap();
        write_yaml_atomic(&repo.environment_path(orphan_id), &orphan).unwrap();
        repo.write_journal(&PendingTransaction::create_environment(orphan_id))
            .unwrap();
        let list = repository(temp.path()).list_environments().await.unwrap();
        assert_eq!(list.environments.len(), 1);
        assert!(!repo.environment_path(orphan_id).exists());
        assert!(!repo.journal_path().exists());

        // 2. Committed create (file valid + apix references id): journal cleared, env kept.
        let committed_id = "env-11111111111111111111111111111111";
        let committed_file = EnvironmentFile {
            format_version: 1,
            id: committed_id.into(),
            revision: "rev-committed".into(),
            name: "Committed".into(),
            variables: vec![],
        };
        write_yaml_atomic(&repo.environment_path(committed_id), &committed_file).unwrap();
        let mut workspace = repo.read_workspace_file().unwrap();
        workspace.environments.push(committed_id.into());
        workspace.active_environment = Some(committed_id.into());
        repo.write_workspace_file_checked(&workspace).unwrap();
        repo.write_journal(&PendingTransaction::create_environment(committed_id))
            .unwrap();
        let reopened = repository(temp.path());
        let list = reopened.list_environments().await.unwrap();
        assert_eq!(list.environments.len(), 2);
        assert_eq!(list.active_environment_id.as_ref().unwrap().0, committed_id);
        assert!(repo.environment_path(committed_id).exists());
        assert!(!repo.journal_path().exists());

        // 3. Dangling create reference (apix references id, file missing): repaired.
        let dangling_id = "env-22222222222222222222222222222222";
        let mut workspace = repo.read_workspace_file().unwrap();
        workspace.environments.push(dangling_id.into());
        workspace.active_environment = Some(dangling_id.into());
        repo.write_workspace_file_checked(&workspace).unwrap();
        repo.write_journal(&PendingTransaction::create_environment(dangling_id))
            .unwrap();
        let list = repository(temp.path()).list_environments().await.unwrap();
        assert_eq!(list.environments.len(), 2);
        assert!(!list.environments.iter().any(|env| env.id.0 == dangling_id));
        assert_eq!(
            list.active_environment_id.as_ref().unwrap().0,
            "env-default"
        );
        let workspace = repo.read_workspace_file().unwrap();
        assert!(!workspace.environments.iter().any(|id| id == dangling_id));
        assert!(!repo.journal_path().exists());

        // 4. Uncommitted delete (apix still references valid env): journal cleared, env kept.
        repo.write_journal(&PendingTransaction::delete_environment(committed_id))
            .unwrap();
        let list = repository(temp.path()).list_environments().await.unwrap();
        assert!(list.environments.iter().any(|env| env.id.0 == committed_id));
        assert!(repo.environment_path(committed_id).exists());
        assert!(!repo.journal_path().exists());

        // 5. Committed delete (apix no longer references id, orphan file remains): cleaned.
        let mut workspace = repo.read_workspace_file().unwrap();
        workspace.environments.retain(|id| id != committed_id);
        if workspace.active_environment.as_deref() == Some(committed_id) {
            workspace.active_environment = workspace.environments.first().cloned();
        }
        repo.write_workspace_file_checked(&workspace).unwrap();
        repo.write_journal(&PendingTransaction::delete_environment(committed_id))
            .unwrap();
        let list = repository(temp.path()).list_environments().await.unwrap();
        assert_eq!(list.environments.len(), 1);
        assert!(!repo.environment_path(committed_id).exists());
        assert!(!repo.journal_path().exists());

        // 6. Dangling delete (apix references missing file + journal): reference repaired.
        let missing_id = "env-33333333333333333333333333333333";
        let mut workspace = repo.read_workspace_file().unwrap();
        workspace.environments.push(missing_id.into());
        workspace.active_environment = Some(missing_id.into());
        repo.write_workspace_file_checked(&workspace).unwrap();
        repo.write_journal(&PendingTransaction::delete_environment(missing_id))
            .unwrap();
        let list = repository(temp.path()).list_environments().await.unwrap();
        assert_eq!(list.environments.len(), 1);
        assert_eq!(
            list.active_environment_id.as_ref().unwrap().0,
            "env-default"
        );
        assert!(!repo.journal_path().exists());
    }

    #[tokio::test]
    async fn environment_delete_cleanup_failure_keeps_journal_and_retries_on_next_open() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let orphan_id = "env-44444444444444444444444444444444";
        // Committed delete state: apix no longer references id, path is a directory so removal fails.
        let blocked_path = repo.environment_path(orphan_id);
        fs::create_dir_all(&blocked_path).unwrap();
        fs::write(blocked_path.join("keep.txt"), b"x").unwrap();
        repo.write_journal(&PendingTransaction::delete_environment(orphan_id))
            .unwrap();
        let error = repository(temp.path()).open().await.unwrap_err();
        assert_eq!(error.code, error_codes::STORAGE_ERROR);
        assert!(repo.journal_path().exists());

        fs::remove_dir_all(&blocked_path).unwrap();
        let reopened = repository(temp.path());
        reopened.open().await.unwrap();
        assert!(!repo.journal_path().exists());
        let list = reopened.list_environments().await.unwrap();
        assert_eq!(list.environments.len(), 1);
    }

    #[tokio::test]
    async fn environment_file_validation_rejects_unsupported_versions_and_mismatched_ids() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let env_path = repo.environment_path("env-default");
        let original = fs::read_to_string(&env_path).unwrap();

        fs::write(
            &env_path,
            original.replace("id: env-default", "id: env-other"),
        )
        .unwrap();
        let mismatch = repo.list_environments().await.unwrap_err();
        assert_eq!(mismatch.code, error_codes::STORAGE_ERROR);
        assert_eq!(
            mismatch.message,
            "Environment file id does not match its filename"
        );

        fs::write(
            &env_path,
            original.replace("formatVersion: 1", "formatVersion: 2"),
        )
        .unwrap();
        let unsupported = repo.list_environments().await.unwrap_err();
        assert_eq!(unsupported.code, error_codes::UNSUPPORTED_FORMAT);

        fs::write(&env_path, original).unwrap();
        let mut workspace = repo.read_workspace_file().unwrap();
        workspace.environments = vec!["../escape".into()];
        repo.write_workspace_file_checked(&workspace).unwrap();
        let invalid_id = repo.list_environments().await.unwrap_err();
        assert_eq!(invalid_id.code, error_codes::STORAGE_ERROR);
        assert_eq!(invalid_id.message, "Workspace environment id is invalid");
    }

    #[tokio::test]
    async fn environment_writes_respect_workspace_lock_and_active_variables_resolve() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let created = repo.create_environment("Staging".into()).await.unwrap();
        let staging = created.environments.last().unwrap().clone();
        repo.update_environment(env_draft(
            &staging.id.0,
            Some(&staging.revision),
            "Staging",
            vec![
                EnvironmentVariable::plain("region", "eu-west", true),
                EnvironmentVariable::plain("region", "disabled", false),
            ],
        ))
        .await
        .unwrap();
        let variables = repo.active_environment_variables().await.unwrap();
        assert_eq!(variables.len(), 2);
        assert_eq!(variables[0].value.as_deref(), Some("eu-west"));
        assert!(!variables[1].enabled);

        let guard = repo.lock().unwrap();
        let blocked = repository(temp.path())
            .with_lock_timeout(Duration::from_millis(50))
            .delete_environment(&staging.id)
            .await
            .unwrap_err();
        assert_eq!(blocked.code, error_codes::WORKSPACE_LOCKED);
        drop(guard);
        let after = repo.delete_environment(&staging.id).await.unwrap();
        assert_eq!(after.environments.len(), 1);
        assert_eq!(
            after.active_environment_id.as_ref().unwrap().0,
            "env-default"
        );
    }

    fn bearer_create(name: &str) -> AuthConfigCreate {
        AuthConfigCreate {
            name: name.into(),
            spec: apix_core::domain::AuthConfigSpec::bearer(),
        }
    }

    fn basic_create(name: &str, username: &str) -> AuthConfigCreate {
        AuthConfigCreate {
            name: name.into(),
            spec: apix_core::domain::AuthConfigSpec {
                auth_type: AuthType::Basic,
                username: Some(username.into()),
                api_key_name: None,
                api_key_location: None,
            },
        }
    }

    fn api_key_create(name: &str, key_name: &str, location: ApiKeyLocation) -> AuthConfigCreate {
        AuthConfigCreate {
            name: name.into(),
            spec: apix_core::domain::AuthConfigSpec {
                auth_type: AuthType::ApiKey,
                username: None,
                api_key_name: Some(key_name.into()),
                api_key_location: Some(location),
            },
        }
    }

    #[tokio::test]
    async fn auth_config_crud_persists_secret_refs_only_and_lists_in_order() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let apix_initial = fs::read_to_string(repo.workspace_path()).unwrap();
        assert!(!apix_initial.contains("authConfigs"));

        let bearer = repo
            .create_auth_config(bearer_create("Bearer"))
            .await
            .unwrap();
        assert!(is_safe_auth_id(bearer.id.as_str()));
        assert_eq!(bearer.auth_type(), AuthType::Bearer);
        assert_eq!(
            bearer.secret_ref().to_uri(),
            format!("keychain://apix-rust/auth/{}/token", bearer.id.as_str())
        );
        let basic = repo
            .create_auth_config(basic_create("Basic", "alice"))
            .await
            .unwrap();
        let api_key_header = repo
            .create_auth_config(api_key_create(
                "Header Key",
                "X-Api-Key",
                ApiKeyLocation::Header,
            ))
            .await
            .unwrap();
        let api_key_query = repo
            .create_auth_config(api_key_create(
                "Query Key",
                "api_key",
                ApiKeyLocation::Query,
            ))
            .await
            .unwrap();
        assert_ne!(bearer.id, basic.id);

        let bearer_path = repo.auth_config_path(bearer.id.as_str());
        let yaml = fs::read_to_string(&bearer_path).unwrap();
        assert!(yaml.contains("formatVersion: 1"));
        assert!(yaml.contains(&format!("id: {}", bearer.id.as_str())));
        assert!(yaml.contains("name: Bearer"));
        assert!(yaml.contains("type: bearer"));
        assert!(yaml.contains(&format!(
            "tokenSecretRef: keychain://apix-rust/auth/{}/token",
            bearer.id.as_str()
        )));
        assert!(!yaml.contains("passwordSecretRef"));
        assert!(yaml.contains(&format!("revision: {}", bearer.revision)));

        let basic_yaml = fs::read_to_string(repo.auth_config_path(basic.id.as_str())).unwrap();
        assert!(basic_yaml.contains("type: basic"));
        assert!(basic_yaml.contains("username: alice"));
        assert!(basic_yaml.contains(&format!(
            "passwordSecretRef: keychain://apix-rust/auth/{}/password",
            basic.id.as_str()
        )));

        let header_yaml =
            fs::read_to_string(repo.auth_config_path(api_key_header.id.as_str())).unwrap();
        assert!(header_yaml.contains("type: apiKey"));
        assert!(header_yaml.contains("apiKeyName: X-Api-Key"));
        assert!(header_yaml.contains("apiKeyLocation: header"));
        assert!(header_yaml.contains(&format!(
            "apiKeyValueSecretRef: keychain://apix-rust/auth/{}/apiKey",
            api_key_header.id.as_str()
        )));
        let query_yaml =
            fs::read_to_string(repo.auth_config_path(api_key_query.id.as_str())).unwrap();
        assert!(query_yaml.contains("apiKeyLocation: query"));

        let apix = fs::read_to_string(repo.workspace_path()).unwrap();
        assert!(apix.contains("authConfigs:"));
        assert!(apix.contains(&format!("- {}", bearer.id.as_str())));

        let reopened = repository(temp.path());
        let listed = reopened.list_auth_configs().await.unwrap();
        assert_eq!(
            listed
                .iter()
                .map(|item| item.id.clone())
                .collect::<Vec<_>>(),
            vec![
                bearer.id.clone(),
                basic.id.clone(),
                api_key_header.id.clone(),
                api_key_query.id.clone()
            ]
        );
        let loaded = reopened.load_auth_config(&basic.id).await.unwrap();
        assert_eq!(loaded, basic);

        let missing_id = AuthId("auth-ffffffffffffffffffffffffffffffff".into());
        let missing = reopened.load_auth_config(&missing_id).await.unwrap_err();
        assert_eq!(missing.code, error_codes::AUTH_NOT_FOUND);
        assert!(!missing.retryable);
        let invalid = reopened
            .load_auth_config(&AuthId("../escape".into()))
            .await
            .unwrap_err();
        assert_eq!(invalid.code, error_codes::INVALID_INPUT);

        // Rename updates name/revision and persists; baseRevision conflict is reported.
        let renamed = reopened
            .update_auth_config(AuthConfigDraft {
                id: bearer.id.clone(),
                name: "Renamed Bearer".into(),
                spec: apix_core::domain::AuthConfigSpec::bearer(),
                base_revision: Some(bearer.revision.clone()),
            })
            .await
            .unwrap();
        assert_eq!(renamed.name, "Renamed Bearer");
        assert_ne!(renamed.revision, bearer.revision);
        let reloaded = repository(temp.path())
            .load_auth_config(&bearer.id)
            .await
            .unwrap();
        assert_eq!(reloaded, renamed);

        let conflict = reopened
            .update_auth_config(AuthConfigDraft {
                id: bearer.id.clone(),
                name: "Stale".into(),
                spec: apix_core::domain::AuthConfigSpec::bearer(),
                base_revision: Some(bearer.revision.clone()),
            })
            .await
            .unwrap_err();
        assert_eq!(conflict.code, error_codes::SAVE_CONFLICT);
        assert_eq!(
            conflict.details.get("currentRevision"),
            Some(&renamed.revision)
        );

        let type_change = reopened
            .update_auth_config(AuthConfigDraft {
                id: bearer.id.clone(),
                name: "Changed".into(),
                spec: apix_core::domain::AuthConfigSpec {
                    auth_type: AuthType::Basic,
                    username: Some("alice".into()),
                    api_key_name: None,
                    api_key_location: None,
                },
                base_revision: Some(renamed.revision.clone()),
            })
            .await
            .unwrap_err();
        assert_eq!(type_change.code, error_codes::INVALID_INPUT);
        assert_eq!(type_change.field_errors[0].field, "type");
        assert_eq!(
            repository(temp.path())
                .load_auth_config(&bearer.id)
                .await
                .unwrap(),
            renamed
        );

        let deleted = reopened.delete_auth_config(&basic.id).await.unwrap();
        assert_eq!(deleted, basic);
        assert!(!repo.auth_config_path(basic.id.as_str()).exists());
        let apix_after = fs::read_to_string(repo.workspace_path()).unwrap();
        assert!(!apix_after.contains(basic.id.as_str()));
        let after = reopened.list_auth_configs().await.unwrap();
        assert_eq!(after.len(), 3);
        let delete_missing = reopened.delete_auth_config(&basic.id).await.unwrap_err();
        assert_eq!(delete_missing.code, error_codes::AUTH_NOT_FOUND);
    }

    #[tokio::test]
    async fn request_auth_ref_roundtrips_and_legacy_requests_default_to_none() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let auth = repo
            .create_auth_config(bearer_create("Bearer"))
            .await
            .unwrap();

        let mut with_auth = sample_draft("GET", "http://127.0.0.1:8787/echo");
        with_auth.auth_ref = Some(auth.id.as_str().to_owned());
        let saved = repo.save_request(with_auth).await.unwrap();
        assert_eq!(saved.auth_ref.as_deref(), Some(auth.id.as_str()));
        let yaml = fs::read_to_string(
            temp.path()
                .join("collections")
                .join(DEFAULT_COLLECTION_ID)
                .join("requests")
                .join(format!("{}.yaml", saved.id.0)),
        )
        .unwrap();
        assert!(yaml.contains(&format!("authRef: {}", auth.id.as_str())));
        let loaded = repository(temp.path())
            .load_request(&saved.id)
            .await
            .unwrap();
        assert_eq!(loaded, saved);

        let mut plain = sample_draft("GET", "http://127.0.0.1:8787/echo");
        plain.auth_ref = None;
        let saved_plain = repo.save_request(plain).await.unwrap();
        assert_eq!(saved_plain.auth_ref, None);
        let plain_yaml = fs::read_to_string(
            temp.path()
                .join("collections")
                .join(DEFAULT_COLLECTION_ID)
                .join("requests")
                .join(format!("{}.yaml", saved_plain.id.0)),
        )
        .unwrap();
        assert!(!plain_yaml.contains("authRef"));
        let legacy = plain_yaml.replace("formatVersion: 1\n", "");
        fs::write(
            temp.path()
                .join("collections")
                .join(DEFAULT_COLLECTION_ID)
                .join("requests")
                .join(format!("{}.yaml", saved_plain.id.0)),
            format!("formatVersion: 1\n{legacy}"),
        )
        .unwrap();
        let legacy_loaded = repository(temp.path())
            .load_request(&saved_plain.id)
            .await
            .unwrap();
        assert_eq!(legacy_loaded.auth_ref, None);
    }

    #[tokio::test]
    async fn legacy_workspace_without_auth_configs_field_is_compatible_and_stays_untouched() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let workspace = repo.read_workspace_file().unwrap();
        let request_path = request_files(temp.path())[0].clone();
        let request_before = fs::read(&request_path).unwrap();

        // Simulate an old workspace created before authentication support.
        fs::write(
            repo.workspace_path(),
            format!(
                "formatVersion: 1\nid: {}\nname: {}\ncollections:\n  - {}\nenvironments:\n  - env-default\nactiveEnvironment: env-default\n",
                workspace.id, workspace.name, DEFAULT_COLLECTION_ID
            ),
        )
        .unwrap();

        let reopened = repository(temp.path());
        let view = reopened.open().await.unwrap();
        assert_eq!(view.workspace_id, workspace.id);
        assert_eq!(fs::read(&request_path).unwrap(), request_before);
        let listed = reopened.list_auth_configs().await.unwrap();
        assert!(listed.is_empty());
        assert_eq!(fs::read(&request_path).unwrap(), request_before);
        let apix = fs::read_to_string(repo.workspace_path()).unwrap();
        assert!(!apix.contains("authConfigs"));
        let missing = reopened
            .load_auth_config(&AuthId("auth-0123456789abcdef0123456789abcdef".into()))
            .await
            .unwrap_err();
        assert_eq!(missing.code, error_codes::AUTH_NOT_FOUND);

        // Saving a request against the legacy workspace still works and does not add authConfigs.
        reopened
            .save_request(sample_draft("GET", "http://127.0.0.1:8787/echo"))
            .await
            .unwrap();
        assert!(!fs::read_to_string(repo.workspace_path())
            .unwrap()
            .contains("authConfigs"));

        // Explicit empty authConfigs is preserved as an explicit empty list.
        let apix_with_empty = format!(
            "{}authConfigs: []\n",
            fs::read_to_string(repo.workspace_path()).unwrap()
        );
        fs::write(repo.workspace_path(), apix_with_empty.clone()).unwrap();
        let empty_repo = repository(temp.path());
        assert!(empty_repo.list_auth_configs().await.unwrap().is_empty());
        assert_eq!(
            fs::read_to_string(repo.workspace_path()).unwrap(),
            apix_with_empty
        );

        // Creating an auth config adds the optional field and the file.
        let created = empty_repo
            .create_auth_config(bearer_create("Bearer"))
            .await
            .unwrap();
        assert!(repo.auth_config_path(created.id.as_str()).exists());
        assert!(fs::read_to_string(repo.workspace_path())
            .unwrap()
            .contains("authConfigs:"));
    }

    #[tokio::test]
    async fn auth_config_create_write_failures_roll_back_without_orphans_or_journal() {
        for allowed_writes in [0usize, 1usize] {
            let temp = TempDir::new().unwrap();
            let repo = repository(temp.path());
            repo.open().await.unwrap();
            let apix_before = fs::read(repo.workspace_path()).unwrap();

            repo.fail_yaml_writes_after(allowed_writes);
            let error = repo
                .create_auth_config(bearer_create("Bearer"))
                .await
                .unwrap_err();
            assert_eq!(error.code, error_codes::STORAGE_ERROR);
            assert_eq!(fs::read(repo.workspace_path()).unwrap(), apix_before);
            let remaining: Vec<PathBuf> = fs::read_dir(repo.auth_configs_dir())
                .map(|entries| {
                    entries
                        .flatten()
                        .map(|entry| entry.path())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            assert!(remaining.is_empty(), "orphan files left: {remaining:?}");
            assert!(!repo.journal_path().exists());
            assert!(collect_app_temp_files(temp.path()).is_empty());

            let created = repo
                .create_auth_config(bearer_create("Bearer"))
                .await
                .unwrap();
            assert!(repo.auth_config_path(created.id.as_str()).exists());
        }
    }

    #[tokio::test]
    async fn auth_config_update_write_failure_keeps_previous_file_and_revision() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let created = repo
            .create_auth_config(bearer_create("Bearer"))
            .await
            .unwrap();
        let before = fs::read(repo.auth_config_path(created.id.as_str())).unwrap();

        repo.fail_yaml_writes_after(0);
        let error = repo
            .update_auth_config(AuthConfigDraft {
                id: created.id.clone(),
                name: "Renamed".into(),
                spec: apix_core::domain::AuthConfigSpec::bearer(),
                base_revision: Some(created.revision.clone()),
            })
            .await
            .unwrap_err();
        assert_eq!(error.code, error_codes::STORAGE_ERROR);
        assert_eq!(
            fs::read(repo.auth_config_path(created.id.as_str())).unwrap(),
            before
        );
        assert_eq!(repo.load_auth_config(&created.id).await.unwrap(), created);
        assert!(!repo.journal_path().exists());
    }

    #[tokio::test]
    async fn auth_config_crash_recovery_handles_orphans_commits_and_dangling_refs() {
        // 1. Uncommitted create: orphan file + journal, apix has no reference -> rolled back.
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let orphan_id = "auth-0123456789abcdef0123456789abcdef";
        fs::create_dir_all(repo.auth_configs_dir()).unwrap();
        let orphan_config = build_auth_config(
            AuthId(orphan_id.into()),
            "Orphan".into(),
            "rev-orphan".into(),
            &apix_core::domain::AuthConfigSpec::bearer(),
        )
        .unwrap();
        write_yaml_atomic(
            &repo.auth_config_path(orphan_id),
            &AuthConfigFile::from_config(&orphan_config),
        )
        .unwrap();
        repo.write_journal(&PendingTransaction::create_auth_config(orphan_id))
            .unwrap();
        assert!(repository(temp.path())
            .list_auth_configs()
            .await
            .unwrap()
            .is_empty());
        assert!(!repo.auth_config_path(orphan_id).exists());
        assert!(!repo.journal_path().exists());

        // 2. Committed create: valid file + apix reference + journal -> kept, journal cleared.
        let committed_id = "auth-11111111111111111111111111111111";
        let committed_config = build_auth_config(
            AuthId(committed_id.into()),
            "Committed".into(),
            "rev-committed".into(),
            &apix_core::domain::AuthConfigSpec::bearer(),
        )
        .unwrap();
        write_yaml_atomic(
            &repo.auth_config_path(committed_id),
            &AuthConfigFile::from_config(&committed_config),
        )
        .unwrap();
        let mut workspace = repo.read_workspace_file().unwrap();
        workspace.auth_configs.push(committed_id.into());
        workspace.auth_configs_field_present = true;
        repo.write_workspace_file_checked(&workspace).unwrap();
        repo.write_journal(&PendingTransaction::create_auth_config(committed_id))
            .unwrap();
        let listed = repository(temp.path()).list_auth_configs().await.unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id.0, committed_id);
        assert!(repo.auth_config_path(committed_id).exists());
        assert!(!repo.journal_path().exists());

        // 3. Dangling create reference: apix references id, file missing -> reference repaired.
        let dangling_id = "auth-22222222222222222222222222222222";
        let mut workspace = repo.read_workspace_file().unwrap();
        workspace.auth_configs.push(dangling_id.into());
        repo.write_workspace_file_checked(&workspace).unwrap();
        repo.write_journal(&PendingTransaction::create_auth_config(dangling_id))
            .unwrap();
        let listed = repository(temp.path()).list_auth_configs().await.unwrap();
        assert_eq!(listed.len(), 1);
        assert!(!repo
            .read_workspace_file()
            .unwrap()
            .auth_configs
            .iter()
            .any(|id| id == dangling_id));
        assert!(!repo.journal_path().exists());

        // 4. Uncommitted delete: apix still references valid config -> journal cleared, kept.
        repo.write_journal(&PendingTransaction::delete_auth_config(committed_id))
            .unwrap();
        let listed = repository(temp.path()).list_auth_configs().await.unwrap();
        assert_eq!(listed.len(), 1);
        assert!(repo.auth_config_path(committed_id).exists());
        assert!(!repo.journal_path().exists());

        // 5. Committed delete: apix no longer references id, orphan file remains -> removed.
        let mut workspace = repo.read_workspace_file().unwrap();
        workspace.auth_configs.retain(|id| id != committed_id);
        repo.write_workspace_file_checked(&workspace).unwrap();
        repo.write_journal(&PendingTransaction::delete_auth_config(committed_id))
            .unwrap();
        assert!(repository(temp.path())
            .list_auth_configs()
            .await
            .unwrap()
            .is_empty());
        assert!(!repo.auth_config_path(committed_id).exists());
        assert!(!repo.journal_path().exists());

        // 6. Dangling delete: apix references missing file + journal -> reference repaired.
        let missing_id = "auth-33333333333333333333333333333333";
        let mut workspace = repo.read_workspace_file().unwrap();
        workspace.auth_configs.push(missing_id.into());
        repo.write_workspace_file_checked(&workspace).unwrap();
        repo.write_journal(&PendingTransaction::delete_auth_config(missing_id))
            .unwrap();
        assert!(repository(temp.path())
            .list_auth_configs()
            .await
            .unwrap()
            .is_empty());
        assert!(!repo
            .read_workspace_file()
            .unwrap()
            .auth_configs
            .iter()
            .any(|id| id == missing_id));
        assert!(!repo.journal_path().exists());
    }

    #[tokio::test]
    async fn auth_config_delete_cleanup_failure_keeps_journal_and_retries_on_next_open() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let orphan_id = "auth-44444444444444444444444444444444";
        let blocked_path = repo.auth_config_path(orphan_id);
        fs::create_dir_all(&blocked_path).unwrap();
        fs::write(blocked_path.join("keep.txt"), b"x").unwrap();
        repo.write_journal(&PendingTransaction::delete_auth_config(orphan_id))
            .unwrap();

        let error = repository(temp.path()).open().await.unwrap_err();
        assert_eq!(error.code, error_codes::STORAGE_ERROR);
        assert!(repo.journal_path().exists());

        fs::remove_dir_all(&blocked_path).unwrap();
        let reopened = repository(temp.path());
        reopened.open().await.unwrap();
        assert!(!repo.journal_path().exists());
        assert!(reopened.list_auth_configs().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn auth_config_file_validation_rejects_mismatched_ids_versions_extra_fields_and_mixups() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let created = repo
            .create_auth_config(bearer_create("Bearer"))
            .await
            .unwrap();
        let path = repo.auth_config_path(created.id.as_str());
        let original = fs::read_to_string(&path).unwrap();

        fs::write(
            &path,
            original.replace(&format!("id: {}", created.id.as_str()), "id: auth-other"),
        )
        .unwrap();
        let mismatch = repo.list_auth_configs().await.unwrap_err();
        assert_eq!(mismatch.code, error_codes::STORAGE_ERROR);
        assert_eq!(
            mismatch.message,
            "Authentication configuration file id does not match its filename"
        );

        fs::write(
            &path,
            original.replace("formatVersion: 1", "formatVersion: 2"),
        )
        .unwrap();
        let unsupported = repo.list_auth_configs().await.unwrap_err();
        assert_eq!(unsupported.code, error_codes::UNSUPPORTED_FORMAT);

        // Plaintext-like unknown fields are rejected outright (only SecretRefs are allowed).
        fs::write(&path, format!("{original}token: plaintext-value\n")).unwrap();
        let extra = repo.list_auth_configs().await.unwrap_err();
        assert_eq!(extra.code, error_codes::STORAGE_ERROR);
        assert_eq!(
            extra.message,
            "Authentication configuration file is not valid YAML"
        );

        // Type/field mismatch inside the stored file.
        let mut mixed = original.replace(
            &format!(
                "tokenSecretRef: keychain://apix-rust/auth/{}/token",
                created.id.as_str()
            ),
            &format!(
                "tokenSecretRef: keychain://apix-rust/auth/{}/token\nusername: alice",
                created.id.as_str()
            ),
        );
        assert_ne!(mixed, original);
        fs::write(&path, &mixed).unwrap();
        let mixup = repo.list_auth_configs().await.unwrap_err();
        assert_eq!(mixup.code, error_codes::STORAGE_ERROR);
        assert_eq!(
            mixup.message,
            "Stored authentication configuration is invalid"
        );

        // Foreign SecretRef ownership inside the stored file.
        mixed = original.replace(
            &format!(
                "tokenSecretRef: keychain://apix-rust/auth/{}/token",
                created.id.as_str()
            ),
            &format!(
                "tokenSecretRef: keychain://apix-rust/auth/{}/password",
                created.id.as_str()
            ),
        );
        assert_ne!(mixed, original);
        fs::write(&path, &mixed).unwrap();
        let foreign = repo.load_auth_config(&created.id).await.unwrap_err();
        assert_eq!(foreign.code, error_codes::STORAGE_ERROR);

        fs::write(&path, &original).unwrap();
        assert_eq!(repo.load_auth_config(&created.id).await.unwrap(), created);

        // Workspace-level list must contain only safe, unique ids.
        let mut workspace = repo.read_workspace_file().unwrap();
        workspace.auth_configs = vec!["../escape".into()];
        repo.write_workspace_file_checked(&workspace).unwrap();
        let invalid_id = repo.list_auth_configs().await.unwrap_err();
        assert_eq!(invalid_id.code, error_codes::STORAGE_ERROR);
        assert_eq!(
            invalid_id.message,
            "Workspace authentication configuration id is invalid"
        );

        workspace.auth_configs = vec![created.id.as_str().into(), created.id.as_str().into()];
        repo.write_workspace_file_checked(&workspace).unwrap();
        let duplicate = repo.list_auth_configs().await.unwrap_err();
        assert_eq!(duplicate.code, error_codes::STORAGE_ERROR);
        assert_eq!(
            duplicate.message,
            "Workspace authentication configuration list contains duplicates"
        );
    }

    #[tokio::test]
    async fn secret_cleanup_record_roundtrips_validates_and_removes_when_empty() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        assert!(repo.load_secret_cleanup().await.unwrap().is_empty());

        let record = SecretCleanupRecord {
            prefixes: vec!["auth/auth-0123456789abcdef0123456789abcdef/".into()],
            accounts: vec!["auth/auth-0123456789abcdef0123456789abcdef/token".into()],
        };
        repo.save_secret_cleanup(&record).await.unwrap();
        let path = repo.secret_cleanup_path();
        assert!(path.exists());
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"version\": 1"));
        assert!(raw.contains("auth/auth-0123456789abcdef0123456789abcdef/"));
        assert_eq!(
            repository(temp.path()).load_secret_cleanup().await.unwrap(),
            record
        );

        repo.save_secret_cleanup(&SecretCleanupRecord::default())
            .await
            .unwrap();
        assert!(!path.exists());

        for bad in [
            SecretCleanupRecord {
                prefixes: vec!["../escape/".into()],
                accounts: vec![],
            },
            SecretCleanupRecord {
                prefixes: vec![],
                accounts: vec!["auth/../token".into()],
            },
        ] {
            let error = repo.save_secret_cleanup(&bad).await.unwrap_err();
            assert_eq!(error.code, error_codes::STORAGE_ERROR);
        }

        for bad_file in [
            "{\"version\": 2, \"prefixes\": [], \"accounts\": []}",
            "{\"version\": 1, \"prefixes\": [\"auth/../\"], \"accounts\": []}",
            "{\"version\": 1, \"prefixes\": [], \"accounts\": [\"a/../b\"]}",
            "{\"version\": 1, \"prefixes\": [\"auth/auth-0123456789abcdef0123456789abcdef/\", \"auth/auth-0123456789abcdef0123456789abcdef/\"], \"accounts\": []}",
            "{\"version\": 1, \"prefixes\": [], \"accounts\": [\"auth/a/token\", \"auth/a/token\"]}",
            "not-json",
        ] {
            fs::write(&path, bad_file).unwrap();
            let error = repo.load_secret_cleanup().await.unwrap_err();
            assert_eq!(error.code, error_codes::STORAGE_ERROR, "input: {bad_file}");
        }
    }

    #[tokio::test]
    async fn environment_yaml_roundtrips_secret_rows_and_legacy_files_default_to_plain() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let env_id = EnvironmentId("env-0123456789abcdef0123456789abcdef".into());
        let secret_ref = build_secret_ref(&env_id, "api_token").unwrap();
        let variables = vec![
            EnvironmentVariable::plain("region", "eu-west", true),
            EnvironmentVariable::secret("api_token", secret_ref.clone(), true),
            EnvironmentVariable::secret(
                "中文密钥",
                build_secret_ref(&env_id, "中文密钥").unwrap(),
                false,
            ),
        ];
        let yaml = format!(
            "formatVersion: 1\nid: {}\nrevision: rev-1\nname: Staging\nvariables:\n  - key: region\n    enabled: true\n    value: eu-west\n  - key: api_token\n    enabled: true\n    valueKind: secret\n    secretRef: {}\n  - key: 中文密钥\n    enabled: false\n    valueKind: secret\n    secretRef: {}\n",
            env_id.0,
            secret_ref.to_uri(),
            build_secret_ref(&env_id, "中文密钥").unwrap().to_uri()
        );
        let env_path = repo.environment_path(&env_id.0);
        fs::write(&env_path, yaml).unwrap();
        let mut workspace = repo.read_workspace_file().unwrap();
        workspace.environments.push(env_id.0.clone());
        workspace.environments_field_present = true;
        repo.write_workspace_file_checked(&workspace).unwrap();

        let loaded = repo.load_environment(&env_id).await.unwrap();
        assert_eq!(loaded.variables, variables);
        // Stored secret rows never serialize `value`; plain rows keep the legacy shape.
        let file = EnvironmentFile::from_environment(&loaded);
        let serialized = serde_yaml_ng::to_string(&file).unwrap();
        let value: serde_yaml_ng::Value = serde_yaml_ng::from_str(&serialized).unwrap();
        let rows = value["variables"].as_sequence().unwrap();
        assert_eq!(rows[0]["key"], "region");
        assert_eq!(rows[0]["value"], "eu-west");
        assert!(rows[0].get("valueKind").is_none());
        assert!(rows[0].get("secretRef").is_none());
        assert_eq!(rows[1]["valueKind"], "secret");
        assert_eq!(rows[1]["secretRef"], secret_ref.to_uri().as_str());
        assert!(rows[1].get("value").is_none());
        assert!(rows[2].get("value").is_none());
        assert!(!serialized.contains("plaintext"));

        // Legacy YAML without valueKind/secretRef loads as plain with value preserved.
        let legacy_id = "env-11111111111111111111111111111111";
        let legacy_path = repo.environment_path(legacy_id);
        fs::write(
            &legacy_path,
            format!(
                "formatVersion: 1\nid: {legacy_id}\nrevision: rev-1\nname: Legacy\nvariables:\n  - key: host\n    value: legacy.example\n    enabled: true\n"
            ),
        )
        .unwrap();
        workspace.environments.push(legacy_id.into());
        repo.write_workspace_file_checked(&workspace).unwrap();
        let legacy = repo
            .load_environment(&EnvironmentId(legacy_id.into()))
            .await
            .unwrap();
        assert_eq!(legacy.variables.len(), 1);
        assert_eq!(
            legacy.variables[0].value_kind,
            EnvironmentVariableKind::Plain
        );
        assert_eq!(legacy.variables[0].value.as_deref(), Some("legacy.example"));

        // Secret YAML with plaintext value, foreign secretRef or unknown fields is rejected.
        for bad in [
            format!(
                "formatVersion: 1\nid: {}\nrevision: rev-1\nname: Staging\nvariables:\n  - key: api_token\n    enabled: true\n    valueKind: secret\n    secretRef: {}\n    value: leaked\n",
                env_id.0,
                secret_ref.to_uri()
            ),
            format!(
                "formatVersion: 1\nid: {}\nrevision: rev-1\nname: Staging\nvariables:\n  - key: api_token\n    enabled: true\n    valueKind: secret\n    secretRef: keychain://apix-rust/env/{}/other\n",
                env_id.0, env_id.0
            ),
            format!(
                "formatVersion: 1\nid: {}\nrevision: rev-1\nname: Staging\nvariables:\n  - key: api_token\n    enabled: true\n    valueKind: secret\n    secretRef: {}\n    extra: nope\n",
                env_id.0,
                secret_ref.to_uri()
            ),
            format!(
                "formatVersion: 1\nid: {}\nrevision: rev-1\nname: Staging\nvariables:\n  - key: region\n    enabled: true\n    value: eu-west\n    secretRef: {}\n",
                env_id.0,
                secret_ref.to_uri()
            ),
        ] {
            fs::write(&env_path, bad).unwrap();
            let error = repo.load_environment(&env_id).await.unwrap_err();
            assert_eq!(error.code, error_codes::STORAGE_ERROR);
        }
    }

    #[tokio::test]
    async fn secret_cleanup_ledger_accepts_environment_prefixes_and_rejects_unknown() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let record = SecretCleanupRecord {
            prefixes: vec!["env/env-0123456789abcdef0123456789abcdef/".into()],
            accounts: vec![
                "env/env-0123456789abcdef0123456789abcdef/api_token".into(),
                "env/env-0123456789abcdef0123456789abcdef/sha256-faa2e293b33b28a363eee4ae856dd1af"
                    .into(),
            ],
        };
        repo.save_secret_cleanup(&record).await.unwrap();
        assert_eq!(repo.load_secret_cleanup().await.unwrap(), record);
        let error = repo
            .save_secret_cleanup(&SecretCleanupRecord {
                prefixes: vec!["env/../".into()],
                accounts: vec![],
            })
            .await
            .unwrap_err();
        assert_eq!(error.code, error_codes::STORAGE_ERROR);
        repo.save_secret_cleanup(&SecretCleanupRecord::default())
            .await
            .unwrap();
        assert!(!repo.secret_cleanup_path().exists());
    }

    #[tokio::test]
    async fn collection_create_write_failures_roll_back_without_orphans_or_journal() {
        for allowed_writes in [0usize, 1usize] {
            let temp = TempDir::new().unwrap();
            let repo = repository(temp.path());
            repo.open().await.unwrap();
            let apix_before = fs::read(repo.workspace_path()).unwrap();
            repo.fail_yaml_writes_after(allowed_writes);
            let error = repo.create_collection("Second".into()).await.unwrap_err();
            assert_eq!(error.code, error_codes::STORAGE_ERROR);
            assert_eq!(
                fs::read(repo.workspace_path()).unwrap(),
                apix_before,
                "apix.yaml must stay intact after failure at write {allowed_writes}"
            );
            assert!(!repo.journal_path().exists());
            let entries: Vec<PathBuf> = fs::read_dir(temp.path().join("collections"))
                .unwrap()
                .flatten()
                .map(|entry| entry.path())
                .collect();
            assert_eq!(entries.len(), 1, "no orphan collection dir may remain");
            let view = repository(temp.path()).open().await.unwrap();
            assert_eq!(view.collections.len(), 1);
        }
    }

    #[tokio::test]
    async fn delete_collection_commit_failure_and_crash_recovery() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let view = repo.create_collection("Empty".into()).await.unwrap();
        let collection_id = view
            .collections
            .iter()
            .find(|collection| collection.name == "Empty")
            .unwrap()
            .id
            .clone();
        let apix_before = fs::read(repo.workspace_path()).unwrap();

        // Commit point (apix.yaml) failure must leave the collection untouched and clear the journal.
        repo.fail_yaml_writes_after(0);
        let error = repo.delete_collection(&collection_id).await.unwrap_err();
        assert_eq!(error.code, error_codes::STORAGE_ERROR);
        assert_eq!(fs::read(repo.workspace_path()).unwrap(), apix_before);
        assert!(repo.collection_path(&collection_id).exists());
        assert!(!repo.journal_path().exists());

        // Crash before commit: apix.yaml still references the collection -> journal cleared, data kept.
        repo.write_journal(&PendingTransaction::delete_collection(&collection_id))
            .unwrap();
        let view = repository(temp.path()).open().await.unwrap();
        assert!(view
            .collections
            .iter()
            .any(|collection| collection.id == collection_id));
        assert!(!repo.journal_path().exists());

        // Crash after commit: apix.yaml no longer references it -> directory removed, journal cleared.
        let mut workspace = repo.read_workspace_file().unwrap();
        workspace.collections.retain(|id| id != &collection_id);
        write_yaml_atomic(&repo.workspace_path(), &workspace.to_write()).unwrap();
        repo.write_journal(&PendingTransaction::delete_collection(&collection_id))
            .unwrap();
        let view = repository(temp.path()).open().await.unwrap();
        assert!(view
            .collections
            .iter()
            .all(|collection| collection.id != collection_id));
        assert!(!repo.collection_dir(&collection_id).exists());
        assert!(!repo.journal_path().exists());
    }

    #[tokio::test]
    async fn create_collection_crash_recovery_handles_orphans_commits_and_dangling_refs() {
        // Orphan directory + journal, apix.yaml does not reference it -> removed.
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let orphan_id = "col-00000000000000000000000000000001";
        fs::create_dir_all(repo.collection_dir(orphan_id).join("requests")).unwrap();
        repo.write_journal(&PendingTransaction::create_collection(orphan_id))
            .unwrap();
        let view = repository(temp.path()).open().await.unwrap();
        assert_eq!(view.collections.len(), 1);
        assert!(!repo.collection_dir(orphan_id).exists());
        assert!(!repo.journal_path().exists());

        // Dangling reference (apix.yaml references it but file is missing) -> reference dropped.
        let dangling_id = "col-00000000000000000000000000000002";
        let mut workspace = repo.read_workspace_file().unwrap();
        workspace.collections.push(dangling_id.to_owned());
        write_yaml_atomic(&repo.workspace_path(), &workspace.to_write()).unwrap();
        repo.write_journal(&PendingTransaction::create_collection(dangling_id))
            .unwrap();
        let view = repository(temp.path()).open().await.unwrap();
        assert!(view
            .collections
            .iter()
            .all(|collection| collection.id != dangling_id));
        assert!(!repo.journal_path().exists());

        // Committed create: apix.yaml references a valid collection -> kept, journal cleared.
        let committed_id = "col-00000000000000000000000000000003";
        fs::create_dir_all(repo.collection_dir(committed_id).join("requests")).unwrap();
        repo.write_collection_nodes(committed_id, "Committed", &[])
            .unwrap();
        let mut workspace = repo.read_workspace_file().unwrap();
        workspace.collections.push(committed_id.to_owned());
        write_yaml_atomic(&repo.workspace_path(), &workspace.to_write()).unwrap();
        repo.write_journal(&PendingTransaction::create_collection(committed_id))
            .unwrap();
        let view = repository(temp.path()).open().await.unwrap();
        assert!(view
            .collections
            .iter()
            .any(|collection| collection.id == committed_id));
        assert!(!repo.journal_path().exists());
    }

    #[tokio::test]
    async fn delete_request_failure_keeps_file_and_recovery_rules_hold() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let created = repo
            .save_request(sample_draft("GET", "http://127.0.0.1:8787/del"))
            .await
            .unwrap();
        let collection_before = fs::read(repo.collection_path(DEFAULT_COLLECTION_ID)).unwrap();
        let request_before =
            fs::read(repo.request_path(DEFAULT_COLLECTION_ID, created.id.as_str())).unwrap();

        // Commit point (collection write) failure: request file must not be deleted.
        repo.fail_yaml_writes_after(0);
        let error = repo.delete_request(&created.id).await.unwrap_err();
        assert_eq!(error.code, error_codes::STORAGE_ERROR);
        assert_eq!(
            fs::read(repo.collection_path(DEFAULT_COLLECTION_ID)).unwrap(),
            collection_before
        );
        assert_eq!(
            fs::read(repo.request_path(DEFAULT_COLLECTION_ID, created.id.as_str())).unwrap(),
            request_before
        );
        assert!(!repo.journal_path().exists());

        // Crash before commit: collection still references request -> file kept, journal cleared.
        repo.write_journal(&PendingTransaction::delete_request(
            DEFAULT_COLLECTION_ID,
            created.id.as_str(),
        ))
        .unwrap();
        let view = repository(temp.path()).open().await.unwrap();
        assert!(view.requests.iter().any(|summary| summary.id == created.id));
        assert!(repo
            .request_path(DEFAULT_COLLECTION_ID, created.id.as_str())
            .exists());
        assert!(!repo.journal_path().exists());

        // Crash after commit: collection no longer references request -> leftover file removed.
        let mut collection = repo
            .read_collection_structure(DEFAULT_COLLECTION_ID)
            .unwrap();
        remove_node_from_tree(&mut collection.nodes, "request", created.id.as_str());
        repo.write_collection_nodes(DEFAULT_COLLECTION_ID, &collection.name, &collection.nodes)
            .unwrap();
        repo.write_journal(&PendingTransaction::delete_request(
            DEFAULT_COLLECTION_ID,
            created.id.as_str(),
        ))
        .unwrap();
        let view = repository(temp.path()).open().await.unwrap();
        assert!(view.requests.iter().all(|summary| summary.id != created.id));
        assert!(!repo
            .request_path(DEFAULT_COLLECTION_ID, created.id.as_str())
            .exists());
        assert!(!repo.journal_path().exists());
    }

    #[tokio::test]
    async fn placement_create_request_failure_and_recovery_use_tree_references() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let created = repo.create_collection("Second".into()).await.unwrap();
        let collection_id = created
            .collections
            .iter()
            .find(|collection| collection.name == "Second")
            .unwrap()
            .id
            .clone();
        let base_revision = created
            .collections
            .iter()
            .find(|collection| collection.id == collection_id)
            .unwrap()
            .revision
            .clone();
        let collection_before = fs::read(repo.collection_path(&collection_id)).unwrap();
        for allowed in [0usize, 1usize] {
            let mut draft = sample_draft("POST", "http://127.0.0.1:8787/placed");
            draft.name = Some("Placed".into());
            repo.fail_yaml_writes_after(allowed);
            let error = repo
                .save_request_with_placement(
                    draft,
                    Some(RequestPlacement {
                        collection_id: collection_id.clone(),
                        parent_folder_id: None,
                        index: None,
                        base_revision: base_revision.clone(),
                    }),
                )
                .await
                .unwrap_err();
            assert_eq!(error.code, error_codes::STORAGE_ERROR);
            assert_eq!(
                fs::read(repo.collection_path(&collection_id)).unwrap(),
                collection_before
            );
            assert!(!repo.journal_path().exists());
            let requests_dir = repo.collection_dir(&collection_id).join("requests");
            let count = fs::read_dir(&requests_dir).unwrap().count();
            assert_eq!(
                count, 0,
                "no orphan request file after failure at write {allowed}"
            );
        }

        // New-format collection commit recovery: reference exists + valid file -> keep both.
        let request_id = "req-00000000000000000000000000000009";
        let file = repo.seed_request(request_id);
        write_yaml_atomic(&repo.request_path(&collection_id, request_id), &file).unwrap();
        let mut nodes = vec![CollectionNode::Request {
            request_id: request_id.to_owned(),
        }];
        repo.write_collection_nodes(&collection_id, "Second", &nodes)
            .unwrap();
        repo.write_journal(&PendingTransaction::create_request(
            &collection_id,
            request_id,
        ))
        .unwrap();
        let view = repository(temp.path()).open().await.unwrap();
        assert!(view
            .requests
            .iter()
            .any(|summary| summary.id.0 == request_id));
        assert!(!repo.journal_path().exists());

        // Dangling tree reference in new format is repaired by dropping the node.
        let dangling_id = "req-0000000000000000000000000000000a";
        nodes.push(CollectionNode::Request {
            request_id: dangling_id.to_owned(),
        });
        repo.write_collection_nodes(&collection_id, "Second", &nodes)
            .unwrap();
        repo.write_journal(&PendingTransaction::create_request(
            &collection_id,
            dangling_id,
        ))
        .unwrap();
        let view = repository(temp.path()).open().await.unwrap();
        assert!(view
            .requests
            .iter()
            .all(|summary| summary.id.0 != dangling_id));
        let repaired = repository(temp.path()).open().await.unwrap();
        let collection = repaired
            .collections
            .iter()
            .find(|collection| collection.id == collection_id)
            .unwrap();
        assert_eq!(collection.request_ids, vec![request_id.to_owned()]);
        assert!(!repo.journal_path().exists());
    }

    #[tokio::test]
    async fn example_list_skips_entries_removed_after_directory_enumeration() {
        let temp = TempDir::new().unwrap();
        let repo = repository(temp.path());
        repo.open().await.unwrap();
        let request = repo
            .save_request(sample_draft("GET", "http://127.0.0.1:8787/list-race"))
            .await
            .unwrap();
        let snapshot = SavedExampleRequest::from_request_draft(&sample_draft(
            "POST",
            "http://127.0.0.1:8787/example",
        ));
        let example = repo
            .save_example(SavedExampleDraft {
                id: None,
                request_id: request.id.0.clone(),
                name: "Existing".into(),
                request: snapshot,
                response: None,
                base_revision: None,
            })
            .await
            .unwrap();
        // Simulate an entry returned by read_dir that vanished before its file read.
        let vanished = "ex-00000000000000000000000000000000".to_owned();
        let summaries = repo
            .read_example_summaries_for_ids(
                DEFAULT_COLLECTION_ID,
                request.id.as_str(),
                vec![example.id.clone(), vanished],
            )
            .unwrap();
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].id, example.id);
    }
}
