//! Globals and per-collection variables persistence and optimistic-concurrency updates.

use super::*;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GlobalsFile {
    format_version: u32,
    revision: String,
    variables: Vec<KeyValueFile>,
}

impl GlobalsFile {
    fn into_scope(self) -> Result<PlainVariableScope, AppError> {
        self.into_scope_version(WORKSPACE_FORMAT_VERSION)
    }

    pub(super) fn into_scope_v2(self) -> Result<PlainVariableScope, AppError> {
        self.into_scope_version(apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2)
    }

    pub(super) fn from_scope_v2(scope: &PlainVariableScope) -> Result<Self, AppError> {
        let revision = scope
            .revision
            .clone()
            .filter(|value| is_safe_revision(value))
            .ok_or_else(|| AppError::storage("Globals file has an invalid revision"))?;
        Ok(Self {
            format_version: apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2,
            revision,
            variables: scope.variables.iter().map(Into::into).collect(),
        })
    }

    fn into_scope_version(self, expected_version: u32) -> Result<PlainVariableScope, AppError> {
        if self.format_version != expected_version {
            return Err(AppError::storage(
                "Globals file formatVersion is not supported",
            ));
        }
        if !is_safe_revision(&self.revision) {
            return Err(AppError::storage("Globals file has an invalid revision"));
        }
        let variables: Vec<KeyValue> = self.variables.into_iter().map(Into::into).collect();
        if !validate_plain_variable_rows(&variables, "variables").is_empty() {
            return Err(AppError::storage("Globals file has invalid variables"));
        }
        Ok(PlainVariableScope {
            variables,
            revision: Some(self.revision),
        })
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CollectionVariablesFile {
    format_version: u32,
    collection_id: String,
    revision: String,
    variables: Vec<KeyValueFile>,
}

impl CollectionVariablesFile {
    fn into_scope(self, expected_collection_id: &str) -> Result<PlainVariableScope, AppError> {
        self.into_scope_version(expected_collection_id, WORKSPACE_FORMAT_VERSION)
    }

    pub(super) fn into_scope_v2(
        self,
        expected_collection_id: &str,
    ) -> Result<PlainVariableScope, AppError> {
        self.into_scope_version(
            expected_collection_id,
            apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2,
        )
    }

    pub(super) fn from_scope_v2(
        collection_id: &str,
        scope: &PlainVariableScope,
    ) -> Result<Self, AppError> {
        let revision = scope
            .revision
            .clone()
            .filter(|value| is_safe_revision(value))
            .ok_or_else(|| {
                AppError::storage("Collection variables file has an invalid revision")
            })?;
        Ok(Self {
            format_version: apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2,
            collection_id: collection_id.to_owned(),
            revision,
            variables: scope.variables.iter().map(Into::into).collect(),
        })
    }

    fn into_scope_version(
        mut self,
        expected_collection_id: &str,
        expected_version: u32,
    ) -> Result<PlainVariableScope, AppError> {
        if self.format_version != expected_version {
            return Err(AppError::storage(
                "Collection variables file formatVersion is not supported",
            ));
        }
        if self.collection_id != expected_collection_id {
            return Err(AppError::storage(
                "Collection variables file collectionId does not match its collection",
            ));
        }
        if !is_safe_revision(&self.revision) {
            return Err(AppError::storage(
                "Collection variables file has an invalid revision",
            ));
        }
        let variables: Vec<KeyValue> = std::mem::take(&mut self.variables)
            .into_iter()
            .map(Into::into)
            .collect();
        if !validate_plain_variable_rows(&variables, "variables").is_empty() {
            return Err(AppError::storage(
                "Collection variables file has invalid variables",
            ));
        }
        Ok(PlainVariableScope {
            variables,
            revision: Some(self.revision),
        })
    }
}

impl FileWorkspaceRepository {
    pub(super) fn read_globals_file(&self) -> Result<Option<PlainVariableScope>, AppError> {
        let path = self.globals_path();
        let raw = match fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(AppError::storage("Failed to read globals file")),
        };
        let file: GlobalsFile = serde_yaml_ng::from_str(&raw)
            .map_err(|_| AppError::storage("Globals file is not valid YAML"))?;
        file.into_scope().map(Some)
    }

    pub(super) fn read_collection_variables_file(
        &self,
        collection_id: &str,
    ) -> Result<Option<PlainVariableScope>, AppError> {
        let path = self.collection_variables_path(collection_id);
        let raw = match fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => {
                return Err(AppError::storage(
                    "Failed to read collection variables file",
                ))
            }
        };
        let file: CollectionVariablesFile = serde_yaml_ng::from_str(&raw)
            .map_err(|_| AppError::storage("Collection variables file is not valid YAML"))?;
        file.into_scope(collection_id).map(Some)
    }

    pub(super) fn write_collection_variables_import(
        &self,
        collection_id: &str,
        revision: String,
        variables: &[KeyValue],
    ) -> Result<(), AppError> {
        let file = CollectionVariablesFile {
            format_version: WORKSPACE_FORMAT_VERSION,
            collection_id: collection_id.to_owned(),
            revision,
            variables: variables.iter().map(Into::into).collect(),
        };
        self.write_yaml_checked(&self.collection_variables_path(collection_id), &file)
    }

    pub(super) async fn load_globals_impl(&self) -> Result<PlainVariableScope, AppError> {
        // Read-only path: missing globals.yaml yields empty variables with revision null and
        // never creates or rewrites any file.
        Ok(self.read_globals_file()?.unwrap_or_default())
    }

    pub(super) async fn update_globals_impl(
        &self,
        variables: Vec<KeyValue>,
        base_revision: Option<String>,
    ) -> Result<PlainVariableScope, AppError> {
        let issues = validate_plain_variable_rows(&variables, "variables");
        if !issues.is_empty() {
            return Err(AppError::validation("Globals validation failed", issues));
        }
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let current = self.read_globals_file()?;
        let current_revision = current.as_ref().and_then(|scope| scope.revision.as_deref());
        if base_revision.as_deref() != current_revision {
            return Err(AppError::global_variables_conflict(current_revision));
        }
        let revision = self.ids.next_id("rev");
        let file = GlobalsFile {
            format_version: WORKSPACE_FORMAT_VERSION,
            revision: revision.clone(),
            variables: variables.iter().map(Into::into).collect(),
        };
        self.write_yaml_checked(&self.globals_path(), &file)?;
        Ok(PlainVariableScope {
            variables,
            revision: Some(revision),
        })
    }

    pub(super) async fn load_collection_variables_impl(
        &self,
        collection_id: &str,
    ) -> Result<PlainVariableScope, AppError> {
        self.ensure_collection_exists(collection_id)?;
        Ok(self
            .read_collection_variables_file(collection_id)?
            .unwrap_or_default())
    }

    pub(super) async fn update_collection_variables_impl(
        &self,
        collection_id: &str,
        variables: Vec<KeyValue>,
        base_revision: Option<String>,
    ) -> Result<PlainVariableScope, AppError> {
        if !is_safe_collection_id(collection_id) {
            return Err(AppError::collection_not_found());
        }
        let issues = validate_plain_variable_rows(&variables, "variables");
        if !issues.is_empty() {
            return Err(AppError::validation(
                "Collection variables validation failed",
                issues,
            ));
        }
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        self.ensure_collection_exists(collection_id)?;
        let current = self.read_collection_variables_file(collection_id)?;
        let current_revision = current.as_ref().and_then(|scope| scope.revision.as_deref());
        if base_revision.as_deref() != current_revision {
            return Err(AppError::collection_variables_conflict(current_revision));
        }
        let revision = self.ids.next_id("rev");
        let file = CollectionVariablesFile {
            format_version: WORKSPACE_FORMAT_VERSION,
            collection_id: collection_id.to_owned(),
            revision: revision.clone(),
            variables: variables.iter().map(Into::into).collect(),
        };
        self.write_yaml_checked(&self.collection_variables_path(collection_id), &file)?;
        Ok(PlainVariableScope {
            variables,
            revision: Some(revision),
        })
    }
}

pub(super) fn parse_globals_file_v2(raw: &str) -> Result<PlainVariableScope, AppError> {
    let file: GlobalsFile = serde_yaml_ng::from_str(raw)
        .map_err(|_| AppError::storage("Globals file is not valid YAML"))?;
    file.into_scope_v2()
}

pub(super) fn globals_file_v2_yaml(scope: &PlainVariableScope) -> Result<String, AppError> {
    let file = GlobalsFile::from_scope_v2(scope)?;
    serde_yaml_ng::to_string(&file)
        .map_err(|_| AppError::storage("Failed to serialize globals file"))
}

pub(super) fn parse_collection_variables_file_v2(
    raw: &str,
    collection_id: &str,
) -> Result<PlainVariableScope, AppError> {
    let file: CollectionVariablesFile = serde_yaml_ng::from_str(raw)
        .map_err(|_| AppError::storage("Collection variables file is not valid YAML"))?;
    file.into_scope_v2(collection_id)
}

pub(super) fn collection_variables_file_v2_yaml(
    collection_id: &str,
    scope: &PlainVariableScope,
) -> Result<String, AppError> {
    let file = CollectionVariablesFile::from_scope_v2(collection_id, scope)?;
    serde_yaml_ng::to_string(&file)
        .map_err(|_| AppError::storage("Failed to serialize collection variables file"))
}
