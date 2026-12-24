//! Strict YAML file models for v2 workspace root, collection and environment files.

use apix_core::domain::{
    is_safe_auth_id, is_safe_collection_id, is_safe_environment_id, is_safe_local_id,
    validate_collection_v2, validate_environment_content, validate_environment_variable_refs,
    AppError, AuthConfig, AuthMode, Collection, CollectionNode, CollectionV2, Environment,
    EnvironmentId, FieldIssue,
};
use serde::{Deserialize, Serialize};

use super::super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceFileV2 {
    pub format_version: u32,
    pub id: String,
    pub name: String,
    pub collections: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environments: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_environment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth_configs: Option<Vec<String>>,
}

impl WorkspaceFileV2 {
    pub fn parse(raw: &str) -> Result<Self, AppError> {
        serde_yaml_ng::from_str(raw)
            .map_err(|_| AppError::storage("Workspace file is not valid YAML"))
    }

    pub fn to_yaml(&self) -> Result<String, AppError> {
        serde_yaml_ng::to_string(self)
            .map_err(|_| AppError::storage("Failed to serialize workspace file"))
    }

    #[allow(dead_code)]
    pub(super) fn from_v1(workspace: &WorkspaceFile) -> Self {
        Self {
            format_version: apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2,
            id: workspace.id.clone(),
            name: workspace.name.clone(),
            collections: workspace.collections.clone(),
            environments: workspace
                .environments_field_present
                .then(|| workspace.environments.clone()),
            active_environment: workspace
                .environments_field_present
                .then(|| workspace.active_environment.clone())
                .flatten(),
            auth_configs: workspace
                .auth_configs_field_present
                .then(|| workspace.auth_configs.clone()),
        }
    }

    pub fn validate(&self) -> Vec<FieldIssue> {
        let mut issues = Vec::new();
        if !is_safe_local_id(&self.id) {
            issues.push(FieldIssue::new(
                "id",
                "Workspace id must be a safe local identifier",
            ));
        }
        if self.name.trim().is_empty()
            || self.name.len() > 128
            || self.name.trim() != self.name
            || self.name.chars().any(char::is_control)
        {
            issues.push(FieldIssue::new(
                "name",
                "Workspace name must be 1-128 trimmed bytes without control characters",
            ));
        }
        let mut seen_collections = std::collections::BTreeSet::new();
        for (index, collection_id) in self.collections.iter().enumerate() {
            if !is_safe_collection_id(collection_id) {
                issues.push(FieldIssue::new(
                    format!("collections[{index}]"),
                    "Collection id must be col-default or col- followed by 32 lowercase hex characters",
                ));
            } else if !seen_collections.insert(collection_id.as_str()) {
                issues.push(FieldIssue::new(
                    format!("collections[{index}]"),
                    "Duplicate collection id",
                ));
            }
        }
        let environments = self.environments.as_deref().unwrap_or(&[]);
        let mut seen_environments = std::collections::BTreeSet::new();
        for (index, environment_id) in environments.iter().enumerate() {
            if !is_safe_environment_id(environment_id) {
                issues.push(FieldIssue::new(
                    format!("environments[{index}]"),
                    "Environment id is invalid",
                ));
            } else if !seen_environments.insert(environment_id.as_str()) {
                issues.push(FieldIssue::new(
                    format!("environments[{index}]"),
                    "Duplicate environment id",
                ));
            }
        }
        if let Some(active) = &self.active_environment {
            if !environments.iter().any(|id| id == active) {
                issues.push(FieldIssue::new(
                    "activeEnvironment",
                    "activeEnvironment must reference a listed environment or be omitted",
                ));
            }
        }
        let auth_configs = self.auth_configs.as_deref().unwrap_or(&[]);
        let mut seen_auth = std::collections::BTreeSet::new();
        for (index, auth_id) in auth_configs.iter().enumerate() {
            if !is_safe_auth_id(auth_id) {
                issues.push(FieldIssue::new(
                    format!("authConfigs[{index}]"),
                    "Authentication configuration id is invalid",
                ));
            } else if !seen_auth.insert(auth_id.as_str()) {
                issues.push(FieldIssue::new(
                    format!("authConfigs[{index}]"),
                    "Duplicate authentication configuration id",
                ));
            }
        }
        issues
    }

    pub fn into_validated(self) -> Result<Self, AppError> {
        if self.format_version != apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2 {
            return Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "Workspace formatVersion is not supported",
                false,
            ));
        }
        let issues = self.validate();
        if !issues.is_empty() {
            return Err(AppError::storage_with_issues(
                "Workspace file is invalid",
                issues,
            ));
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct CollectionFileV2 {
    pub(super) format_version: u32,
    pub(super) id: String,
    pub(super) name: String,
    pub(super) revision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) auth_mode: Option<AuthModeFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) auth_ref: Option<String>,
    pub(super) nodes: Vec<CollectionNodeFile>,
}

impl CollectionFileV2 {
    pub(super) fn parse(raw: &str) -> Result<Self, AppError> {
        serde_yaml_ng::from_str(raw)
            .map_err(|_| AppError::storage("Collection file is not valid YAML"))
    }

    pub(super) fn to_yaml(&self) -> Result<String, AppError> {
        serde_yaml_ng::to_string(self)
            .map_err(|_| AppError::storage("Failed to serialize collection file"))
    }

    pub(super) fn from_domain(collection: &CollectionV2) -> Self {
        Self {
            format_version: apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2,
            id: collection.id.clone(),
            name: collection.name.clone(),
            revision: collection.revision.clone(),
            auth_mode: (collection.auth_mode != AuthMode::None)
                .then(|| collection.auth_mode.into()),
            auth_ref: collection.auth_ref.clone(),
            nodes: collection.nodes.iter().cloned().map(Into::into).collect(),
        }
    }

    pub(super) fn into_domain(
        self,
        expected_collection_id: &str,
    ) -> Result<CollectionV2, AppError> {
        if self.format_version != apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2 {
            return Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "Collection formatVersion is not supported",
                false,
            ));
        }
        if self.id != expected_collection_id {
            return Err(AppError::storage(
                "Collection file id does not match its layout",
            ));
        }
        let nodes: Vec<CollectionNode> = self.nodes.into_iter().map(Into::into).collect();
        let collection = CollectionV2 {
            id: self.id,
            name: self.name,
            revision: self.revision,
            auth_mode: self.auth_mode.map(Into::into).unwrap_or(AuthMode::None),
            auth_ref: self.auth_ref,
            nodes,
        };
        let issues = validate_collection_v2(&collection);
        if !issues.is_empty() {
            return Err(AppError::storage_with_issues(
                "Collection file is invalid",
                issues,
            ));
        }
        Ok(collection)
    }
}

pub(super) fn collection_view_from_v2(value: CollectionV2) -> Collection {
    let mut collection = Collection::new(value.id, value.name, Some(value.revision), value.nodes);
    collection.auth_mode = value.auth_mode;
    collection.auth_ref = value.auth_ref;
    collection
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct EnvironmentFileV2 {
    pub(super) format_version: u32,
    pub(super) id: String,
    pub(super) revision: String,
    pub(super) name: String,
    #[serde(default)]
    pub(super) variables: Vec<EnvironmentVariableFile>,
}

impl EnvironmentFileV2 {
    pub(super) fn parse(raw: &str) -> Result<Self, AppError> {
        serde_yaml_ng::from_str(raw)
            .map_err(|_| AppError::storage("Environment file is not valid YAML"))
    }

    pub(super) fn to_yaml(&self) -> Result<String, AppError> {
        serde_yaml_ng::to_string(self)
            .map_err(|_| AppError::storage("Failed to serialize environment file"))
    }

    pub(super) fn from_domain(environment: &Environment) -> Self {
        Self {
            format_version: apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2,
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

    pub(super) fn into_domain(
        self,
        expected_environment_id: &str,
    ) -> Result<Environment, AppError> {
        if self.format_version != apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2 {
            return Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "Environment file formatVersion is not supported",
                false,
            ));
        }
        if self.id != expected_environment_id || !is_safe_environment_id(&self.id) {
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
}

pub(super) fn parse_auth_config_file_v2(raw: &str) -> Result<AuthConfig, AppError> {
    let file: super::super::AuthConfigFile = serde_yaml_ng::from_str(raw)
        .map_err(|_| AppError::storage("Authentication configuration file is not valid YAML"))?;
    file.into_config_version(apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2)
}

pub(super) fn auth_config_file_v2_yaml(config: &AuthConfig) -> Result<String, AppError> {
    let file = super::super::AuthConfigFile::from_config_version(
        config,
        apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2,
    );
    serde_yaml_ng::to_string(&file)
        .map_err(|_| AppError::storage("Failed to serialize authentication configuration"))
}
