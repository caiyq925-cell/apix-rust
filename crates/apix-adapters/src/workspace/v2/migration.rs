//! Six-step v1 → v2 migration orchestration:
//! scan → plan → target validation → hash backup → staging write + v2 reload → atomic replace,
//! plus journal-driven crash recovery and offline rollback.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use apix_core::domain::{
    collection_request_ids, sha256_hex, AppError, Collection, CollectionNode,
    HttpRequestModelMigratorV1ToV2, RequestModelMigrator,
};
use apix_core::ports::IdGenerator;
use serde::{Deserialize, Serialize};
use serde_yaml_ng::Value;
use uuid::Uuid;

use crate::ids::UuidGenerator;

use super::super::lock::{acquire_workspace_lock, DEFAULT_LOCK_TIMEOUT};
use super::super::FileWorkspaceRepository;
use super::backup;
use super::files::WorkspaceFileV2;
use super::journal::{
    backup_dir_relative, cleanup_staging_and_journal, cleanup_stale_temp_files,
    is_safe_relative_path, MigrationJournal, MigrationJournalPhase,
};
use super::V2Workspace;

const SOURCE_FORMAT_VERSION: u32 = 1;
const TARGET_FORMAT_VERSION: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationAssets {
    pub collections: usize,
    pub folders: usize,
    pub requests: usize,
    pub examples: usize,
    pub environments: usize,
    pub auth_configs: usize,
    pub globals: usize,
    pub collection_variables: usize,
    pub network: usize,
    pub files: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationFilePlan {
    pub path: String,
    pub kind: String,
    pub id: Option<String>,
    pub source_bytes: u64,
    pub source_sha256: String,
    pub target_bytes: u64,
    pub target_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationPlan {
    pub source_format_version: u32,
    pub target_format_version: u32,
    pub assets: MigrationAssets,
    pub files: Vec<MigrationFilePlan>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationReport {
    pub migration_id: String,
    pub backup_dir: String,
    pub plan: MigrationPlan,
}

struct PlannedDocument {
    path: String,
    kind: &'static str,
    id: Option<String>,
    source_bytes: Vec<u8>,
    target_bytes: Vec<u8>,
}

struct BuiltPlan {
    plan: MigrationPlan,
    documents: Vec<PlannedDocument>,
    workspace_id: String,
    collection_ids: Vec<String>,
    request_ids: Vec<String>,
}

fn conflict() -> AppError {
    AppError::migration_conflict()
}

fn map_scan_error(_error: AppError) -> AppError {
    conflict()
}

fn scan<T>(result: Result<T, AppError>) -> Result<T, AppError> {
    result.map_err(map_scan_error)
}

fn repository(root: &Path) -> FileWorkspaceRepository {
    FileWorkspaceRepository::new(root.to_path_buf(), Arc::new(UuidGenerator))
}

fn count_folders(nodes: &[CollectionNode]) -> usize {
    nodes
        .iter()
        .map(|node| match node {
            CollectionNode::Folder { children, .. } => 1 + count_folders(children),
            CollectionNode::Request { .. } => 0,
        })
        .sum()
}

fn add_document(
    root: &Path,
    documents: &mut Vec<PlannedDocument>,
    seen: &mut BTreeSet<String>,
    path: &str,
    kind: &'static str,
    id: Option<String>,
    target_bytes: Vec<u8>,
) -> Result<(), AppError> {
    if !is_safe_relative_path(path) || !seen.insert(path.to_owned()) {
        return Err(conflict());
    }
    let source_bytes = fs::read(root.join(path)).map_err(|_| conflict())?;
    documents.push(PlannedDocument {
        path: path.to_owned(),
        kind,
        id,
        source_bytes,
        target_bytes,
    });
    Ok(())
}

fn build_plan(root: &Path) -> Result<BuiltPlan, AppError> {
    let repo = repository(root);
    let workspace = scan(repo.read_workspace_file())?;
    let _ = scan(repo.build_workspace_view())?;
    let migrator = HttpRequestModelMigratorV1ToV2;
    let mut documents = Vec::new();
    let mut seen = BTreeSet::new();

    let workspace_v2 = WorkspaceFileV2::from_v1(&workspace);
    let workspace_yaml = workspace_v2.to_yaml().map_err(|_| conflict())?;
    let reparsed_workspace =
        WorkspaceFileV2::parse(&workspace_yaml).and_then(WorkspaceFileV2::into_validated);
    let reparsed_workspace = reparsed_workspace.map_err(|_| conflict())?;
    if reparsed_workspace.id != workspace.id
        || reparsed_workspace.name != workspace.name
        || reparsed_workspace.collections != workspace.collections
        || reparsed_workspace.environments != workspace_v2.environments
        || reparsed_workspace.active_environment != workspace_v2.active_environment
        || reparsed_workspace.auth_configs != workspace_v2.auth_configs
    {
        return Err(conflict());
    }
    add_document(
        root,
        &mut documents,
        &mut seen,
        "apix.yaml",
        "workspace",
        Some(workspace.id.clone()),
        workspace_yaml.into_bytes(),
    )?;

    let mut collection_ids = Vec::new();
    let mut request_ids = Vec::new();
    let mut folders = 0;
    let mut requests = 0;
    let mut examples = 0;
    let mut collection_variables = 0;

    for collection_id in &workspace.collections {
        let parsed = scan(repo.read_collection(collection_id))?;
        let mut source_collection = Collection::new(
            parsed.id.clone(),
            parsed.name.clone(),
            parsed.revision.clone(),
            parsed.nodes.clone(),
        );
        source_collection.auth_mode = parsed.auth_mode;
        source_collection.auth_ref = parsed.auth_ref.clone();
        let generated_revision = UuidGenerator.next_id("rev");
        let mapped_collection = migrator
            .migrate_collection(&source_collection, &generated_revision)
            .map_err(|_| conflict())?;
        let collection_yaml =
            super::serialize_collection_file_v2(&mapped_collection).map_err(|_| conflict())?;
        let reparsed_collection = super::parse_collection_file_v2(&collection_yaml, collection_id)
            .map_err(|_| conflict())?;
        if reparsed_collection != mapped_collection {
            return Err(conflict());
        }
        add_document(
            root,
            &mut documents,
            &mut seen,
            &format!("collections/{collection_id}/collection.yaml"),
            "collection",
            Some(collection_id.clone()),
            collection_yaml.into_bytes(),
        )?;
        collection_ids.push(collection_id.clone());
        folders += count_folders(&parsed.nodes);

        for request_id in collection_request_ids(&parsed.nodes) {
            let definition = scan(repo.read_request_file(collection_id, &request_id))?;
            let mapped = migrator.migrate_request(&definition);
            let request_yaml = super::serialize_request_file_v2(&mapped).map_err(|_| conflict())?;
            let reparsed_request =
                super::parse_request_file_v2(&request_yaml).map_err(|_| conflict())?;
            if reparsed_request != mapped || mapped.id.as_str() != request_id {
                return Err(conflict());
            }
            add_document(
                root,
                &mut documents,
                &mut seen,
                &format!("collections/{collection_id}/requests/{request_id}.yaml"),
                "request",
                Some(request_id.clone()),
                request_yaml.into_bytes(),
            )?;
            request_ids.push(request_id.clone());
            requests += 1;

            let mut example_ids = scan(repo.list_example_file_ids(collection_id, &request_id))?;
            example_ids.sort();
            for example_id in example_ids {
                let example =
                    scan(repo.read_example_file(collection_id, &request_id, &example_id))?;
                let mapped_example = migrator.migrate_saved_example(&example);
                let example_yaml = super::serialize_saved_example_file_v2(&mapped_example)
                    .map_err(|_| conflict())?;
                let reparsed_example =
                    super::parse_saved_example_file_v2(&example_yaml, &request_id, &example_id)
                        .map_err(|_| conflict())?;
                if reparsed_example != mapped_example {
                    return Err(conflict());
                }
                add_document(
                    root,
                    &mut documents,
                    &mut seen,
                    &format!(
                        "collections/{collection_id}/requests/{request_id}/examples/{example_id}.yaml"
                    ),
                    "example",
                    Some(example_id),
                    example_yaml.into_bytes(),
                )?;
                examples += 1;
            }
        }

        if let Some(scope) = scan(repo.read_collection_variables_file(collection_id))? {
            let variables_yaml =
                super::serialize_collection_variables_file_v2(collection_id, &scope)
                    .map_err(|_| conflict())?;
            let reparsed =
                super::parse_collection_variables_file_v2(&variables_yaml, collection_id)
                    .map_err(|_| conflict())?;
            if reparsed != scope {
                return Err(conflict());
            }
            add_document(
                root,
                &mut documents,
                &mut seen,
                &format!("collections/{collection_id}/variables.yaml"),
                "collectionVariables",
                Some(collection_id.clone()),
                variables_yaml.into_bytes(),
            )?;
            collection_variables += 1;
        }
    }

    let mut environments = 0;
    if workspace.environments_field_present {
        for environment_id in &workspace.environments {
            let environment = scan(repo.read_environment_file(environment_id))?;
            let yaml =
                super::serialize_environment_file_v2(&environment).map_err(|_| conflict())?;
            let reparsed =
                super::parse_environment_file_v2(&yaml, environment_id).map_err(|_| conflict())?;
            if reparsed != environment {
                return Err(conflict());
            }
            add_document(
                root,
                &mut documents,
                &mut seen,
                &format!("environments/{environment_id}.yaml"),
                "environment",
                Some(environment_id.clone()),
                yaml.into_bytes(),
            )?;
            environments += 1;
        }
    }

    let mut auth_configs = 0;
    if workspace.auth_configs_field_present {
        for auth_id in &workspace.auth_configs {
            let config = scan(repo.read_auth_config_file(auth_id))?;
            let yaml = super::serialize_auth_config_file_v2(&config).map_err(|_| conflict())?;
            let reparsed = super::parse_auth_config_file_v2(&yaml).map_err(|_| conflict())?;
            if reparsed != config || config.id.as_str() != auth_id {
                return Err(conflict());
            }
            add_document(
                root,
                &mut documents,
                &mut seen,
                &format!("authConfigs/{auth_id}.yaml"),
                "authConfig",
                Some(auth_id.clone()),
                yaml.into_bytes(),
            )?;
            auth_configs += 1;
        }
    }

    let mut globals = 0;
    if let Some(scope) = scan(repo.read_globals_file())? {
        let yaml = super::serialize_globals_file_v2(&scope).map_err(|_| conflict())?;
        let reparsed = super::parse_globals_file_v2(&yaml).map_err(|_| conflict())?;
        if reparsed != scope {
            return Err(conflict());
        }
        add_document(
            root,
            &mut documents,
            &mut seen,
            "globals.yaml",
            "globals",
            None,
            yaml.into_bytes(),
        )?;
        globals = 1;
    }

    let mut network = 0;
    let network_path = root.join("network.yaml");
    if network_path.is_file() {
        let raw = fs::read_to_string(&network_path).map_err(|_| conflict())?;
        let mut value: Value = serde_yaml_ng::from_str(&raw).map_err(|_| conflict())?;
        let mapping = value.as_mapping_mut().ok_or_else(conflict)?;
        let version_key = Value::String("formatVersion".into());
        if mapping.get(&version_key).and_then(Value::as_u64)
            != Some(u64::from(SOURCE_FORMAT_VERSION))
        {
            return Err(conflict());
        }
        mapping.insert(
            version_key,
            Value::Number(serde_yaml_ng::Number::from(u64::from(
                TARGET_FORMAT_VERSION,
            ))),
        );
        let candidate = serde_yaml_ng::to_string(&value).map_err(|_| conflict())?;
        let scope = super::parse_network_file_v2(&candidate).map_err(|_| conflict())?;
        let yaml = super::serialize_network_file_v2(&scope).map_err(|_| conflict())?;
        let reparsed = super::parse_network_file_v2(&yaml).map_err(|_| conflict())?;
        if reparsed != scope {
            return Err(conflict());
        }
        add_document(
            root,
            &mut documents,
            &mut seen,
            "network.yaml",
            "network",
            None,
            yaml.into_bytes(),
        )?;
        network = 1;
    }

    documents.sort_by(|left, right| left.path.cmp(&right.path));
    let files = documents
        .iter()
        .map(|document| MigrationFilePlan {
            path: document.path.clone(),
            kind: document.kind.to_owned(),
            id: document.id.clone(),
            source_bytes: document.source_bytes.len() as u64,
            source_sha256: sha256_hex(&document.source_bytes),
            target_bytes: document.target_bytes.len() as u64,
            target_sha256: sha256_hex(&document.target_bytes),
        })
        .collect();
    let assets = MigrationAssets {
        collections: collection_ids.len(),
        folders,
        requests,
        examples,
        environments,
        auth_configs,
        globals,
        collection_variables,
        network,
        files: documents.len(),
    };
    Ok(BuiltPlan {
        plan: MigrationPlan {
            source_format_version: SOURCE_FORMAT_VERSION,
            target_format_version: TARGET_FORMAT_VERSION,
            assets,
            files,
        },
        documents,
        workspace_id: workspace.id,
        collection_ids,
        request_ids,
    })
}

fn new_migration_id() -> String {
    Uuid::new_v4().simple().to_string()
}

fn verify_staging(staging_root: &Path, built: &BuiltPlan) -> Result<(), AppError> {
    let staged = V2Workspace::open(staging_root).map_err(|_| conflict())?;
    if staged.format_version() != TARGET_FORMAT_VERSION {
        return Err(conflict());
    }
    let view = staged.view();
    if view.workspace_id != built.workspace_id {
        return Err(conflict());
    }
    let staged_collections: Vec<&str> = view
        .collections
        .iter()
        .map(|collection| collection.id.as_str())
        .collect();
    let expected_collections: Vec<&str> = built.collection_ids.iter().map(String::as_str).collect();
    if staged_collections != expected_collections {
        return Err(conflict());
    }
    let staged_requests: Vec<&str> = view
        .requests
        .iter()
        .map(|request| request.id.as_str())
        .collect();
    let expected_requests: Vec<&str> = built.request_ids.iter().map(String::as_str).collect();
    if staged_requests != expected_requests {
        return Err(conflict());
    }
    Ok(())
}

fn apply_documents(root: &Path, documents: &[PlannedDocument]) -> Result<(), AppError> {
    for document in documents
        .iter()
        .filter(|document| document.path != "apix.yaml")
    {
        super::super::atomic_write(&root.join(&document.path), &document.target_bytes)
            .map_err(|_| AppError::storage("Failed to apply migrated workspace files"))?;
    }
    let commit = documents
        .iter()
        .find(|document| document.path == "apix.yaml")
        .ok_or_else(|| AppError::storage("Failed to apply migrated workspace files"))?;
    super::super::atomic_write(&root.join("apix.yaml"), &commit.target_bytes)
        .map_err(|_| AppError::storage("Failed to apply migrated workspace files"))?;
    Ok(())
}

fn verify_applied(root: &Path, journal: &MigrationJournal) -> Result<(), AppError> {
    for entry in &journal.files {
        let bytes = fs::read(root.join(&entry.path))
            .map_err(|_| AppError::storage("Failed to verify migrated workspace files"))?;
        if sha256_hex(&bytes) != entry.sha256 {
            return Err(AppError::storage(
                "Failed to verify migrated workspace files",
            ));
        }
    }
    Ok(())
}

pub fn migrate_workspace_v1_to_v2(root: &Path) -> Result<MigrationReport, AppError> {
    let process_lock = Mutex::new(());
    let _guard = acquire_workspace_lock(root, &process_lock, DEFAULT_LOCK_TIMEOUT)?;
    cleanup_stale_temp_files(root);
    let built = build_plan(root)?;
    let migration_id = new_migration_id();
    let source_files: Vec<(String, String)> = built
        .plan
        .files
        .iter()
        .map(|file| (file.path.clone(), file.source_sha256.clone()))
        .collect();
    let _manifest = backup::create_backup(root, &migration_id, &built.workspace_id, &source_files)?;

    let staging_root = super::journal::staging_dir(root, &migration_id);
    for document in &built.documents {
        if let Err(error) =
            super::super::atomic_write(&staging_root.join(&document.path), &document.target_bytes)
                .map_err(|_| AppError::storage("Failed to write migration staging"))
        {
            cleanup_staging_and_journal(root, &migration_id);
            backup::remove_backup(root, &migration_id);
            return Err(error);
        }
    }
    if let Err(error) = verify_staging(&staging_root, &built) {
        cleanup_staging_and_journal(root, &migration_id);
        backup::remove_backup(root, &migration_id);
        return Err(error);
    }

    let commit_document = built
        .documents
        .iter()
        .find(|document| document.path == "apix.yaml")
        .ok_or_else(|| AppError::storage("Failed to write migration staging"))?;
    let journal = MigrationJournal {
        version: super::journal::JOURNAL_VERSION,
        migration_id: migration_id.clone(),
        phase: MigrationJournalPhase::Applying,
        workspace_id: built.workspace_id.clone(),
        backup_dir: backup_dir_relative(&migration_id),
        staging_dir: super::journal::staging_dir_relative(&migration_id),
        commit_file: "apix.yaml".to_owned(),
        commit_sha256: sha256_hex(&commit_document.target_bytes),
        files: built
            .documents
            .iter()
            .map(|document| super::journal::JournalFileEntry {
                path: document.path.clone(),
                sha256: sha256_hex(&document.target_bytes),
            })
            .collect(),
    };
    if let Err(error) = journal.write(root) {
        cleanup_staging_and_journal(root, &migration_id);
        backup::remove_backup(root, &migration_id);
        return Err(error);
    }

    if let Err(error) = apply_documents(root, &built.documents) {
        if backup::restore_from_backup(root, &migration_id, Some(&journal.files)).is_ok() {
            cleanup_staging_and_journal(root, &migration_id);
        }
        return Err(error);
    }
    if let Err(error) = verify_applied(root, &journal) {
        if backup::restore_from_backup(root, &migration_id, Some(&journal.files)).is_ok() {
            cleanup_staging_and_journal(root, &migration_id);
        }
        return Err(error);
    }

    let mut committed = journal.clone();
    committed.phase = MigrationJournalPhase::Committed;
    committed.write(root)?;
    cleanup_staging_and_journal(root, &migration_id);
    Ok(MigrationReport {
        migration_id,
        backup_dir: backup_dir_relative(&journal.migration_id),
        plan: built.plan,
    })
}
