//! V0.1-010 auth use cases: tree auth updates, effective authentication inheritance and
//! auth configuration management.

use super::*;
use crate::domain::{AuthMode, AuthSetting, TreeAuthUpdate};

pub(super) struct ResolvedRequestAuth {
    pub normalized_auth_ref: Option<String>,
    pub config: Option<AuthConfig>,
}

impl Application {
    pub(super) fn invalid_pending_parent_folder(message: &str) -> AppError {
        AppError::validation(
            "Request validation failed",
            vec![FieldIssue::new("parentFolderId", message)],
        )
    }

    /// Validates the pending draft folder context against the target collection without falling
    /// back to the collection root when the folder is malformed, missing or belongs elsewhere.
    pub(super) async fn validate_pending_parent_folder(
        &self,
        collection_id: &str,
        folder_id: &str,
    ) -> Result<(), AppError> {
        if !domain::is_safe_folder_id(folder_id) {
            return Err(Self::invalid_pending_parent_folder(
                "Invalid folder identifier",
            ));
        }
        let collection = match self
            .inner
            .deps
            .workspace
            .load_collection(collection_id)
            .await
        {
            Ok(collection) => collection,
            Err(error) if error.code == error_codes::COLLECTION_NOT_FOUND => {
                return Err(Self::invalid_pending_parent_folder(
                    "Target folder was not found in the target collection",
                ))
            }
            Err(error) => return Err(error),
        };
        if !matches!(
            domain::find_folder(&collection.nodes, folder_id),
            Some(domain::CollectionNode::Folder { .. })
        ) {
            return Err(Self::invalid_pending_parent_folder(
                "Target folder was not found in the target collection",
            ));
        }
        Ok(())
    }

    pub(super) async fn resolve_request_auth(
        &self,
        collection_id: Option<&str>,
        request_id: Option<&RequestId>,
        parent_folder_id: Option<&str>,
        auth_mode: Option<AuthMode>,
        auth_ref: &Option<String>,
        validation_message: &str,
    ) -> Result<ResolvedRequestAuth, AppError> {
        let normalized_auth_ref = domain::validate_request_auth_fields(auth_mode, auth_ref, "")
            .map_err(|issue| AppError::validation(validation_message, vec![issue]))?;
        let mut folder_chain: Vec<AuthSetting> = Vec::new();
        let mut collection_setting = AuthSetting::none();
        if let Some(collection_id) = collection_id.filter(|id| domain::is_safe_collection_id(id)) {
            let collection = self
                .inner
                .deps
                .workspace
                .load_collection(collection_id)
                .await?;
            if let Some(request_id) = request_id {
                folder_chain =
                    domain::folder_auth_chain_for_request(&collection.nodes, request_id.as_str())
                        .unwrap_or_default();
            } else if let Some(folder_id) = parent_folder_id {
                folder_chain = domain::folder_auth_chain_for_folder(&collection.nodes, folder_id)
                    .unwrap_or_default();
            }
            collection_setting = AuthSetting {
                mode: collection.auth_mode,
                auth_ref: collection.auth_ref.clone(),
            };
        }
        let effective = domain::resolve_effective_auth(
            auth_mode,
            normalized_auth_ref.as_deref(),
            &folder_chain,
            &collection_setting,
        )
        .map_err(|issue| AppError::validation(validation_message, vec![issue]))?;
        let config = match &effective.auth_id {
            Some(auth_id) => Some(self.inner.deps.workspace.load_auth_config(auth_id).await?),
            None => None,
        };
        let _ = effective;
        Ok(ResolvedRequestAuth {
            normalized_auth_ref,
            config,
        })
    }

    pub async fn tree_auth_update(
        &self,
        update: TreeAuthUpdate,
    ) -> Result<WorkspaceView, AppError> {
        let validation = |issue: FieldIssue| {
            AppError::validation("Authentication validation failed", vec![issue])
        };
        if !domain::is_safe_collection_id(&update.collection_id) {
            return Err(validation(FieldIssue::new(
                "collectionId",
                "Collection id must be col- followed by 32 lowercase hex characters",
            )));
        }
        let (mode, normalized_ref) = match update.node_kind.as_str() {
            "collection" => {
                if update.auth_mode == AuthMode::Inherit {
                    return Err(validation(FieldIssue::new(
                        "authMode",
                        "authMode inherit is not allowed on a collection",
                    )));
                }
                let normalized =
                    domain::validate_collection_auth_fields(update.auth_mode, &update.auth_ref)
                        .map_err(validation)?;
                (update.auth_mode, normalized)
            }
            "folder" => {
                match update.node_id.as_deref() {
                    Some(id) if domain::is_safe_folder_id(id) => {}
                    Some(_) => {
                        return Err(validation(FieldIssue::new(
                            "nodeId",
                            "Folder id must be fld- followed by 32 lowercase hex characters",
                        )))
                    }
                    None => {
                        return Err(validation(FieldIssue::new(
                            "nodeId",
                            "nodeId is required for folder authentication",
                        )))
                    }
                }
                let normalized =
                    domain::validate_folder_auth_fields(update.auth_mode, &update.auth_ref, "")
                        .map_err(validation)?;
                (update.auth_mode, normalized)
            }
            _ => {
                return Err(validation(FieldIssue::new(
                    "nodeKind",
                    "nodeKind must be collection or folder",
                )))
            }
        };
        if mode == AuthMode::Config {
            let auth_id = AuthId(
                normalized_ref
                    .clone()
                    .expect("validated config mode always carries an authRef"),
            );
            self.inner.deps.workspace.load_auth_config(&auth_id).await?;
        }
        self.inner
            .deps
            .workspace
            .update_tree_auth(TreeAuthUpdate {
                auth_ref: normalized_ref,
                ..update
            })
            .await
    }

    // -----------------------------------------------------------------
    // OAuth2 commands
    // -----------------------------------------------------------------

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
        let config = self.inner.deps.workspace.load_auth_config(id).await?;
        if !config.params.accepts_secret_write() {
            return Err(AppError::validation(
                "Authentication validation failed",
                vec![FieldIssue::new(
                    "value",
                    "OAuth2 public clients do not use a client secret",
                )],
            ));
        }
        let value_ok = match config.auth_type() {
            domain::AuthType::JwtBearer => domain::is_valid_jwt_signing_key(value),
            _ => domain::is_valid_secret_value(value),
        };
        if !value_ok {
            let message = if config.auth_type() == domain::AuthType::JwtBearer {
                "JWT signing key must be 32-4096 bytes and must not contain NUL, CR or LF"
            } else {
                "Secret value must be 1-4096 bytes and must not contain NUL, CR or LF"
            };
            return Err(AppError::validation(
                "Authentication validation failed",
                vec![FieldIssue::new("value", message)],
            ));
        }
        let account = config
            .secret_ref()
            .expect("accepted auth types carry a canonical secret ref")
            .account();
        self.inner
            .deps
            .keychain
            .set_secret(account, value)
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
        if let Some(secret_ref) = config.secret_ref() {
            match self.inner.deps.keychain.delete_secret(secret_ref.account()) {
                Ok(()) | Err(domain::KeychainError::NotFound) => {}
                Err(error) => return Err(domain::keychain_error_to_app(error)),
            }
        }
        self.auth_list().await
    }

    async fn auth_views(&self, configs: Vec<AuthConfig>) -> Result<AuthConfigList, AppError> {
        let mut views = Vec::with_capacity(configs.len());
        for config in configs {
            let secret_configured = match config.secret_ref() {
                Some(secret_ref) => self
                    .inner
                    .deps
                    .keychain
                    .get_secret(secret_ref.account())
                    .is_ok(),
                None => false,
            };
            let oauth2_status = if config.auth_type() == domain::AuthType::OAuth2 {
                let id = &config.id;
                let access_raw = self
                    .inner
                    .deps
                    .keychain
                    .get_secret(&domain::oauth2_access_token_account(id))
                    .ok();
                let access_token_configured = access_raw.is_some();
                let expires_at = access_raw
                    .as_deref()
                    .and_then(domain::OAuth2TokenRecord::from_json)
                    .and_then(|record| record.expires_at);
                let refresh_token_configured = self
                    .inner
                    .deps
                    .keychain
                    .get_secret(&domain::oauth2_refresh_token_account(id))
                    .is_ok_and(|value| !value.is_empty());
                Some(domain::OAuth2TokenStatus {
                    access_token_configured,
                    refresh_token_configured,
                    expires_at,
                })
            } else {
                None
            };
            views.push(AuthConfigView {
                config,
                secret_configured,
                oauth2_status,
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
        if let Some(secret_ref) = deleted.secret_ref() {
            accounts.insert(secret_ref.account().to_owned());
        }
        if deleted.auth_type() == domain::AuthType::OAuth2 {
            accounts.insert(domain::oauth2_client_secret_account(&deleted.id));
            accounts.insert(domain::oauth2_access_token_account(&deleted.id));
            accounts.insert(domain::oauth2_refresh_token_account(&deleted.id));
        }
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

    pub(super) async fn retry_pending_secret_cleanup(&self) -> Result<(), AppError> {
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
}
