//! formatVersion 2 workspace file models, pure mapping adapters and the read-only/full loader.
//! S1a intentionally has no migration orchestration (scan/backup/atomic replace/rollback).

use apix_core::domain::{
    AppError, AuthConfig, CollectionV2, DataModelV2, Endpoint, EndpointResponseMapV2,
    EndpointTreeV2, Environment, PlainVariableScope, RequestDefinitionV2, SavedExampleV2,
};

mod backup;
mod datamodel_files;
mod datamodel_ipc;
mod datamodel_port;
mod datamodel_schema;
mod datamodel_store;
mod endpoint_files;
mod endpoint_port;
mod endpoint_store;
pub(super) mod files;
mod journal;
mod loader;
mod migration;
pub(super) mod request_files;
pub use backup::{BackupManifest, BackupManifestFile};
pub use datamodel_ipc::{schema_from_ipc, schema_to_ipc};
pub use datamodel_port::V2DataModelWorkspacePort;
pub use endpoint_port::V2EndpointWorkspacePort;
pub use files::WorkspaceFileV2;
pub use journal::{
    resume_migration, rollback_migration, JournalFileEntry, MigrationJournal,
    MigrationJournalPhase, MigrationResumeOutcome, BACKUP_MANIFEST_FILE, BACKUP_ROOT_DIR,
    MIGRATION_JOURNAL_FILE, MIGRATION_STATE_DIR,
};
pub use loader::V2Workspace;
pub use migration::{
    migrate_workspace_v1_to_v2, MigrationAssets, MigrationFilePlan, MigrationPlan, MigrationReport,
};

/// Strict v2 request envelope YAML parsing (protocol/extension consistency and bounds enforced).
pub fn parse_request_file_v2(raw: &str) -> Result<RequestDefinitionV2, AppError> {
    request_files::RequestFileV2::parse(raw)?.into_domain()
}

/// Serializes a v2 request envelope with optional fields omitted canonically.
pub fn serialize_request_file_v2(request: &RequestDefinitionV2) -> Result<String, AppError> {
    request_files::RequestFileV2::from_domain(request).to_yaml()
}

/// Strict v2 DataModel file parsing (`collections/<id>/datamodels/<dmId>.yaml`).
pub fn parse_datamodel_file_v2(raw: &str) -> Result<DataModelV2, AppError> {
    datamodel_files::DataModelFileV2::parse(raw)?.into_domain()
}

/// Serializes a v2 DataModel file with optional fields omitted canonically.
pub fn serialize_datamodel_file_v2(model: &DataModelV2) -> Result<String, AppError> {
    datamodel_files::DataModelFileV2::from_domain(model).to_yaml()
}

/// Strict v2 response map parsing (`collections/<id>/responses/<endpointId>.yaml`).
pub fn parse_response_map_file_v2(raw: &str) -> Result<EndpointResponseMapV2, AppError> {
    datamodel_files::EndpointResponseMapFileV2::parse(raw)?.into_domain()
}

/// Serializes a v2 response map file with optional fields omitted canonically.
pub fn serialize_response_map_file_v2(map: &EndpointResponseMapV2) -> Result<String, AppError> {
    datamodel_files::EndpointResponseMapFileV2::from_domain(map).to_yaml()
}

/// Strict v2 endpoint file parsing (`collections/<id>/endpoints/<endpointId>.yaml`).
pub fn parse_endpoint_file_v2(raw: &str) -> Result<Endpoint, AppError> {
    endpoint_files::EndpointFileV2::parse(raw)?.into_domain()
}

/// Serializes a v2 endpoint file with optional fields omitted canonically.
pub fn serialize_endpoint_file_v2(endpoint: &Endpoint) -> Result<String, AppError> {
    endpoint_files::EndpointFileV2::from_domain(endpoint).to_yaml()
}

/// Strict v2 endpoint tree parsing (`collections/<id>/endpoints.yaml`).
pub fn parse_endpoint_tree_file_v2(
    raw: &str,
    expected_collection_id: &str,
) -> Result<EndpointTreeV2, AppError> {
    endpoint_files::EndpointTreeFileV2::parse(raw)?.into_domain(expected_collection_id)
}

/// Serializes a v2 endpoint tree file with optional fields omitted canonically.
pub fn serialize_endpoint_tree_file_v2(tree: &EndpointTreeV2) -> Result<String, AppError> {
    endpoint_files::EndpointTreeFileV2::from_domain(tree).to_yaml()
}

/// Strict v2 saved example parsing (request snapshot is the shared content body).
pub fn parse_saved_example_file_v2(
    raw: &str,
    expected_request_id: &str,
    expected_example_id: &str,
) -> Result<SavedExampleV2, AppError> {
    request_files::SavedExampleFileV2::parse(raw)?
        .into_domain(expected_request_id, expected_example_id)
}

pub fn serialize_saved_example_file_v2(example: &SavedExampleV2) -> Result<String, AppError> {
    request_files::SavedExampleFileV2::from_domain(example).to_yaml()
}

pub fn parse_collection_file_v2(
    raw: &str,
    expected_collection_id: &str,
) -> Result<CollectionV2, AppError> {
    files::CollectionFileV2::parse(raw)?.into_domain(expected_collection_id)
}

pub fn serialize_collection_file_v2(collection: &CollectionV2) -> Result<String, AppError> {
    files::CollectionFileV2::from_domain(collection).to_yaml()
}

pub fn parse_environment_file_v2(
    raw: &str,
    expected_environment_id: &str,
) -> Result<Environment, AppError> {
    files::EnvironmentFileV2::parse(raw)?.into_domain(expected_environment_id)
}

pub fn serialize_environment_file_v2(environment: &Environment) -> Result<String, AppError> {
    files::EnvironmentFileV2::from_domain(environment).to_yaml()
}

pub fn parse_auth_config_file_v2(raw: &str) -> Result<AuthConfig, AppError> {
    files::parse_auth_config_file_v2(raw)
}

pub fn serialize_auth_config_file_v2(config: &AuthConfig) -> Result<String, AppError> {
    files::auth_config_file_v2_yaml(config)
}

pub fn parse_globals_file_v2(raw: &str) -> Result<PlainVariableScope, AppError> {
    super::variable_scopes::parse_globals_file_v2(raw)
}

pub fn serialize_globals_file_v2(scope: &PlainVariableScope) -> Result<String, AppError> {
    super::variable_scopes::globals_file_v2_yaml(scope)
}

pub fn parse_collection_variables_file_v2(
    raw: &str,
    collection_id: &str,
) -> Result<PlainVariableScope, AppError> {
    super::variable_scopes::parse_collection_variables_file_v2(raw, collection_id)
}

pub fn serialize_collection_variables_file_v2(
    collection_id: &str,
    scope: &PlainVariableScope,
) -> Result<String, AppError> {
    super::variable_scopes::collection_variables_file_v2_yaml(collection_id, scope)
}

pub fn parse_network_file_v2(raw: &str) -> Result<apix_core::domain::NetworkScope, AppError> {
    super::network::parse_network_file_v2(raw)
}

pub fn serialize_network_file_v2(
    scope: &apix_core::domain::NetworkScope,
) -> Result<String, AppError> {
    super::network::network_file_v2_yaml(scope)
}

#[cfg(test)]
mod tests;
