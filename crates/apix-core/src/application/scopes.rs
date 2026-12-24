//! Variable-scope-aware application use cases (Globals/Collection CRUD, resolved request save).

use super::*;

pub(super) struct OwnedVariableScopes {
    temporary: Vec<KeyValue>,
    environment: Vec<EnvironmentVariable>,
    collection: Vec<KeyValue>,
    global: Vec<KeyValue>,
}

impl OwnedVariableScopes {
    pub(super) fn as_scopes(&self) -> VariableScopes<'_> {
        VariableScopes {
            temporary: &self.temporary,
            environment: &self.environment,
            collection: &self.collection,
            global: &self.global,
        }
    }
}

impl Application {
    pub async fn globals_load(&self) -> Result<PlainVariableScope, AppError> {
        self.inner.deps.workspace.load_globals().await
    }

    pub async fn globals_update(
        &self,
        variables: Vec<KeyValue>,
        base_revision: Option<String>,
    ) -> Result<PlainVariableScope, AppError> {
        let issues = domain::validate_plain_variable_rows(&variables, "variables");
        if !issues.is_empty() {
            return Err(AppError::validation("Globals validation failed", issues));
        }
        self.inner
            .deps
            .workspace
            .update_globals(variables, base_revision)
            .await
    }

    pub async fn collection_variables_load(
        &self,
        collection_id: &str,
    ) -> Result<PlainVariableScope, AppError> {
        Self::validate_collection_id(collection_id)?;
        self.inner
            .deps
            .workspace
            .load_collection_variables(collection_id)
            .await
    }

    pub async fn collection_variables_update(
        &self,
        collection_id: &str,
        variables: Vec<KeyValue>,
        base_revision: Option<String>,
    ) -> Result<PlainVariableScope, AppError> {
        Self::validate_collection_id(collection_id)?;
        let issues = domain::validate_plain_variable_rows(&variables, "variables");
        if !issues.is_empty() {
            return Err(AppError::validation(
                "Collection variables validation failed",
                issues,
            ));
        }
        self.inner
            .deps
            .workspace
            .update_collection_variables(collection_id, variables, base_revision)
            .await
    }

    pub(super) async fn load_owned_scopes(
        &self,
        collection_id: Option<&str>,
        temporary_variables: &[KeyValue],
    ) -> Result<OwnedVariableScopes, AppError> {
        let global = self.inner.deps.workspace.load_globals().await?.variables;
        let collection = match collection_id {
            Some(id) if domain::is_safe_collection_id(id) => {
                self.inner
                    .deps
                    .workspace
                    .load_collection_variables(id)
                    .await?
                    .variables
            }
            _ => Vec::new(),
        };
        let environment = self
            .inner
            .deps
            .workspace
            .active_environment_variables()
            .await?;
        Ok(OwnedVariableScopes {
            temporary: temporary_variables.to_vec(),
            environment,
            collection,
            global,
        })
    }

    pub(super) async fn collection_for_request(
        &self,
        request_id: &RequestId,
    ) -> Result<Option<String>, AppError> {
        match self
            .inner
            .deps
            .workspace
            .request_collection_id(request_id)
            .await
        {
            Ok(collection_id) => Ok(Some(collection_id)),
            Err(error) if error.code == error_codes::REQUEST_NOT_FOUND => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub(super) async fn default_collection_id(&self) -> Result<Option<String>, AppError> {
        self.inner.deps.workspace.default_collection_id().await
    }

    pub async fn request_save_with_placement_and_temporary(
        &self,
        mut draft: RequestDraft,
        placement: Option<RequestPlacement>,
        temporary_variables: Vec<KeyValue>,
    ) -> Result<RequestDefinition, AppError> {
        let temporary_issues =
            domain::validate_plain_variable_rows(&temporary_variables, "temporaryVariables");
        if !temporary_issues.is_empty() {
            return Err(AppError::validation(
                "Request validation failed",
                temporary_issues,
            ));
        }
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
        let collection_id = match &draft.id {
            Some(id) => self.collection_for_request(id).await?,
            None => match &placement {
                Some(placement) if domain::is_safe_collection_id(&placement.collection_id) => {
                    Some(placement.collection_id.clone())
                }
                Some(_) => None,
                None => self.default_collection_id().await?,
            },
        };
        let scopes = self
            .load_owned_scopes(collection_id.as_deref(), &temporary_variables)
            .await?;
        let resolved_request = domain::resolve_request_draft_variables_with_scopes(
            &draft,
            scopes.as_scopes(),
            self.inner.deps.keychain.as_ref(),
            &DeterministicDynamicValues,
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
        let parent_folder_id = placement
            .as_ref()
            .and_then(|placement| placement.parent_folder_id.clone());
        let resolved_auth = self
            .resolve_request_auth(
                collection_id.as_deref(),
                draft.id.as_ref(),
                parent_folder_id.as_deref(),
                draft.auth_mode,
                &draft.auth_ref,
                "Request validation failed",
            )
            .await?;
        draft.auth_ref = resolved_auth.normalized_auth_ref;
        if let Some(config) = &resolved_auth.config {
            let conflicts = domain::validate_auth_header_conflict(&resolved.headers, config);
            if !conflicts.is_empty() {
                return Err(AppError::validation("Request validation failed", conflicts));
            }
        }
        self.inner
            .deps
            .workspace
            .save_request_with_placement(draft, placement)
            .await
    }
}
