//! Workspace transaction-intent journal parsing and encoding used by recovery.

use super::*;

/// Recovery record (transaction intent journal) stored under `.apix/`.
pub const RECOVERY_RECORD_FILE: &str = "pending-tx.json";
pub(crate) const RECOVERY_VERSION: u32 = 1;
pub(crate) const TX_CREATE_REQUEST: &str = "createRequest";
pub(crate) const TX_INIT_WORKSPACE: &str = "initWorkspace";
pub(crate) const TX_CREATE_ENVIRONMENT: &str = "createEnvironment";
pub(crate) const TX_DELETE_ENVIRONMENT: &str = "deleteEnvironment";
pub(crate) const TX_CREATE_AUTH_CONFIG: &str = "createAuthConfig";
pub(crate) const TX_DELETE_AUTH_CONFIG: &str = "deleteAuthConfig";
pub(crate) const TX_CREATE_COLLECTION: &str = "createCollection";
pub(crate) const TX_DELETE_COLLECTION: &str = "deleteCollection";
pub(crate) const TX_DELETE_REQUEST: &str = "deleteRequest";
pub(crate) const TX_APPLY_IMPORT: &str = "applyImport";
pub(crate) const CLEANUP_RECORD_VERSION: u32 = 1;

/// A recovery record is written atomically before a multi-file mutation starts. Its presence
/// tells the next `open`/`save` how to deterministically finish or roll back the mutation.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PendingTransaction {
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    request_ids: Option<Vec<String>>,
}

pub(crate) enum PendingTx {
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
    ApplyImport {
        collection_id: String,
        request_ids: Vec<String>,
    },
}

pub(crate) fn invalid_recovery_record() -> AppError {
    // Explicit failure rule: a corrupt/untrusted recovery record never triggers speculative
    // repair or silent overwrites; workspace YAML stays untouched until an operator inspects it.
    AppError::storage("Workspace recovery record is invalid")
}

impl PendingTransaction {
    pub(crate) fn create_request(collection_id: &str, request_id: &str) -> Self {
        Self {
            version: RECOVERY_VERSION,
            kind: TX_CREATE_REQUEST.to_owned(),
            request_id: Some(request_id.to_owned()),
            collection_id: Some(collection_id.to_owned()),
            workspace_id: None,
            environment_id: None,
            auth_id: None,
            request_ids: None,
        }
    }

    pub(crate) fn init_workspace(request_id: &str, workspace_id: &str) -> Self {
        Self {
            version: RECOVERY_VERSION,
            kind: TX_INIT_WORKSPACE.to_owned(),
            request_id: Some(request_id.to_owned()),
            collection_id: None,
            workspace_id: Some(workspace_id.to_owned()),
            environment_id: None,
            auth_id: None,
            request_ids: None,
        }
    }

    pub(crate) fn create_environment(environment_id: &str) -> Self {
        Self {
            version: RECOVERY_VERSION,
            kind: TX_CREATE_ENVIRONMENT.to_owned(),
            request_id: None,
            collection_id: None,
            workspace_id: None,
            environment_id: Some(environment_id.to_owned()),
            auth_id: None,
            request_ids: None,
        }
    }

    pub(crate) fn delete_environment(environment_id: &str) -> Self {
        Self {
            version: RECOVERY_VERSION,
            kind: TX_DELETE_ENVIRONMENT.to_owned(),
            request_id: None,
            collection_id: None,
            workspace_id: None,
            environment_id: Some(environment_id.to_owned()),
            auth_id: None,
            request_ids: None,
        }
    }

    pub(crate) fn create_auth_config(auth_id: &str) -> Self {
        Self {
            version: RECOVERY_VERSION,
            kind: TX_CREATE_AUTH_CONFIG.to_owned(),
            request_id: None,
            collection_id: None,
            workspace_id: None,
            environment_id: None,
            auth_id: Some(auth_id.to_owned()),
            request_ids: None,
        }
    }

    pub(crate) fn delete_auth_config(auth_id: &str) -> Self {
        Self {
            version: RECOVERY_VERSION,
            kind: TX_DELETE_AUTH_CONFIG.to_owned(),
            request_id: None,
            collection_id: None,
            workspace_id: None,
            environment_id: None,
            auth_id: Some(auth_id.to_owned()),
            request_ids: None,
        }
    }

    pub(crate) fn create_collection(collection_id: &str) -> Self {
        Self {
            version: RECOVERY_VERSION,
            kind: TX_CREATE_COLLECTION.to_owned(),
            request_id: None,
            collection_id: Some(collection_id.to_owned()),
            workspace_id: None,
            environment_id: None,
            auth_id: None,
            request_ids: None,
        }
    }

    pub(crate) fn delete_collection(collection_id: &str) -> Self {
        Self {
            version: RECOVERY_VERSION,
            kind: TX_DELETE_COLLECTION.to_owned(),
            request_id: None,
            collection_id: Some(collection_id.to_owned()),
            workspace_id: None,
            environment_id: None,
            auth_id: None,
            request_ids: None,
        }
    }

    pub(crate) fn delete_request(collection_id: &str, request_id: &str) -> Self {
        Self {
            version: RECOVERY_VERSION,
            kind: TX_DELETE_REQUEST.to_owned(),
            request_id: Some(request_id.to_owned()),
            collection_id: Some(collection_id.to_owned()),
            workspace_id: None,
            environment_id: None,
            auth_id: None,
            request_ids: None,
        }
    }

    pub(crate) fn apply_import(collection_id: &str, request_ids: &[String]) -> Self {
        Self {
            version: RECOVERY_VERSION,
            kind: TX_APPLY_IMPORT.to_owned(),
            request_id: None,
            collection_id: Some(collection_id.to_owned()),
            workspace_id: None,
            environment_id: None,
            auth_id: None,
            request_ids: Some(request_ids.to_vec()),
        }
    }

    pub(crate) fn validate(self) -> Result<PendingTx, AppError> {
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
                    || self.request_ids.is_some()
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
                    || self.request_ids.is_some()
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
                    || self.request_ids.is_some()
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
                    || self.request_ids.is_some()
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
                    || self.request_ids.is_some()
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
                    || self.request_ids.is_some()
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
            TX_APPLY_IMPORT => {
                let collection_id = self.collection_id.ok_or_else(invalid_recovery_record)?;
                let request_ids = self.request_ids.ok_or_else(invalid_recovery_record)?;
                let mut seen = std::collections::BTreeSet::new();
                if self.request_id.is_some()
                    || self.workspace_id.is_some()
                    || self.environment_id.is_some()
                    || self.auth_id.is_some()
                    || !is_safe_collection_id(&collection_id)
                    || request_ids.len() > apix_core::domain::limits::MAX_COLLECTION_NODES
                    || request_ids.iter().any(|id| {
                        !is_safe_local_id(id) || !id.starts_with("req-") || !seen.insert(id.clone())
                    })
                {
                    return Err(invalid_recovery_record());
                }
                Ok(PendingTx::ApplyImport {
                    collection_id,
                    request_ids,
                })
            }
            _ => Err(invalid_recovery_record()),
        }
    }
}
