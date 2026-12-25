//! Hash-verified backup creation and offline restore for v1 → v2 migration.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use apix_core::domain::{is_safe_local_id, sha256_hex, AppError};
use serde::{Deserialize, Serialize};

use super::journal::{
    backup_dir, is_migration_id, is_safe_relative_path, is_sha256_hex, JournalFileEntry,
    BACKUP_MANIFEST_FILE, COMMIT_FILE,
};

const MANIFEST_VERSION: u32 = 1;
const SOURCE_FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupManifest {
    pub version: u32,
    pub migration_id: String,
    pub workspace_id: String,
    pub source_format_version: u32,
    pub files: Vec<BackupManifestFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupManifestFile {
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
}

fn invalid_backup() -> AppError {
    AppError::storage("Workspace backup is invalid")
}

fn verify_backup_failed() -> AppError {
    AppError::storage("Failed to verify workspace backup")
}

impl BackupManifest {
    pub fn validate(&self, expected_migration_id: &str) -> Result<(), AppError> {
        if self.version != MANIFEST_VERSION
            || self.migration_id != expected_migration_id
            || !is_migration_id(&self.migration_id)
            || !is_safe_local_id(&self.workspace_id)
            || self.source_format_version != SOURCE_FORMAT_VERSION
            || self.files.is_empty()
        {
            return Err(invalid_backup());
        }
        let mut seen = BTreeSet::new();
        let mut commit_seen = false;
        for file in &self.files {
            if !is_safe_relative_path(&file.path)
                || file.path == BACKUP_MANIFEST_FILE
                || !is_sha256_hex(&file.sha256)
                || !seen.insert(file.path.as_str())
            {
                return Err(invalid_backup());
            }
            if file.path == COMMIT_FILE {
                commit_seen = true;
            }
        }
        if !commit_seen {
            return Err(invalid_backup());
        }
        Ok(())
    }
}

fn manifest_path(root: &Path, migration_id: &str) -> std::path::PathBuf {
    backup_dir(root, migration_id).join(BACKUP_MANIFEST_FILE)
}

/// Copies every scanned v1 file into `backups/v1-<migrationId>/`, reads each copy back to
/// verify bytes + SHA-256, writes the manifest and reads it back before returning.
pub(super) fn create_backup(
    root: &Path,
    migration_id: &str,
    workspace_id: &str,
    source_files: &[(String, String)],
) -> Result<BackupManifest, AppError> {
    if !is_migration_id(migration_id) {
        return Err(AppError::storage("Failed to create workspace backup"));
    }
    let backup_root = backup_dir(root, migration_id);
    if backup_root.exists() {
        return Err(AppError::storage("Workspace backup already exists"));
    }
    let result = (|| -> Result<BackupManifest, AppError> {
        fs::create_dir_all(&backup_root).map_err(|_| verify_backup_failed())?;
        let mut sorted: Vec<&(String, String)> = source_files.iter().collect();
        sorted.sort_by(|left, right| left.0.cmp(&right.0));
        let mut manifest_files = Vec::with_capacity(sorted.len());
        for (path, expected_sha) in sorted {
            if !is_safe_relative_path(path) || !is_sha256_hex(expected_sha) {
                return Err(verify_backup_failed());
            }
            let source_bytes = fs::read(root.join(path)).map_err(|_| verify_backup_failed())?;
            if sha256_hex(&source_bytes) != *expected_sha {
                return Err(verify_backup_failed());
            }
            let target_path = backup_root.join(path);
            super::super::atomic_write(&target_path, &source_bytes)
                .map_err(|_| verify_backup_failed())?;
            let copied = fs::read(&target_path).map_err(|_| verify_backup_failed())?;
            if copied != source_bytes || sha256_hex(&copied) != *expected_sha {
                return Err(verify_backup_failed());
            }
            manifest_files.push(BackupManifestFile {
                path: path.clone(),
                bytes: copied.len() as u64,
                sha256: sha256_hex(&copied),
            });
        }
        let manifest = BackupManifest {
            version: MANIFEST_VERSION,
            migration_id: migration_id.to_owned(),
            workspace_id: workspace_id.to_owned(),
            source_format_version: SOURCE_FORMAT_VERSION,
            files: manifest_files,
        };
        manifest.validate(migration_id)?;
        let bytes = serde_json::to_vec_pretty(&manifest).map_err(|_| verify_backup_failed())?;
        super::super::atomic_write(&manifest_path(root, migration_id), &bytes)
            .map_err(|_| verify_backup_failed())?;
        let reread =
            fs::read(manifest_path(root, migration_id)).map_err(|_| verify_backup_failed())?;
        let reread: BackupManifest =
            serde_json::from_slice(&reread).map_err(|_| verify_backup_failed())?;
        reread.validate(migration_id)?;
        if reread != manifest {
            return Err(verify_backup_failed());
        }
        Ok(manifest)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&backup_root);
        let _ = fs::remove_dir(root.join(super::journal::BACKUP_ROOT_DIR));
    }
    result
}

pub(super) fn read_verified_manifest(
    root: &Path,
    migration_id: &str,
) -> Result<BackupManifest, AppError> {
    if !is_migration_id(migration_id) {
        return Err(invalid_backup());
    }
    let raw = fs::read(manifest_path(root, migration_id)).map_err(|_| invalid_backup())?;
    let manifest: BackupManifest = serde_json::from_slice(&raw).map_err(|_| invalid_backup())?;
    manifest.validate(migration_id)?;
    let backup_root = backup_dir(root, migration_id);
    for file in &manifest.files {
        let path = backup_root.join(&file.path);
        let metadata = fs::symlink_metadata(&path).map_err(|_| verify_backup_failed())?;
        if !metadata.file_type().is_file() {
            return Err(verify_backup_failed());
        }
        let bytes = fs::read(&path).map_err(|_| verify_backup_failed())?;
        if bytes.len() as u64 != file.bytes || sha256_hex(&bytes) != file.sha256 {
            return Err(verify_backup_failed());
        }
    }
    Ok(manifest)
}

/// Restores every backup file to the workspace root with atomic writes, then verifies every
/// restored file byte-for-byte against the manifest. The backup is verified before any root
/// write; missing/tampered files return `STORAGE_ERROR` without touching the root.
pub(super) fn restore_from_backup(
    root: &Path,
    migration_id: &str,
    target_files: Option<&[JournalFileEntry]>,
) -> Result<BackupManifest, AppError> {
    let manifest = read_verified_manifest(root, migration_id)?;
    if manifest.migration_id != migration_id
        || manifest.source_format_version != SOURCE_FORMAT_VERSION
        || manifest.files.is_empty()
    {
        return Err(invalid_backup());
    }
    let backup_root = backup_dir(root, migration_id);
    let mut restored_entries = Vec::with_capacity(manifest.files.len());
    for file in &manifest.files {
        let bytes = fs::read(backup_root.join(&file.path)).map_err(|_| verify_backup_failed())?;
        if bytes.len() as u64 != file.bytes || sha256_hex(&bytes) != file.sha256 {
            return Err(verify_backup_failed());
        }
        restored_entries.push((file.path.clone(), bytes));
    }
    let backup_paths: BTreeSet<&str> = manifest
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect();
    if let Some(targets) = target_files {
        for entry in targets {
            if backup_paths.contains(entry.path.as_str()) {
                continue;
            }
            if !is_safe_relative_path(&entry.path) {
                return Err(invalid_backup());
            }
            let path = root.join(&entry.path);
            match fs::remove_file(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => return Err(AppError::storage("Failed to restore workspace backup")),
            }
        }
    }
    for (path, bytes) in &restored_entries {
        super::super::atomic_write(&root.join(path), bytes)
            .map_err(|_| AppError::storage("Failed to restore workspace backup"))?;
    }
    for file in &manifest.files {
        let bytes = fs::read(root.join(&file.path)).map_err(|_| verify_backup_failed())?;
        if bytes.len() as u64 != file.bytes || sha256_hex(&bytes) != file.sha256 {
            return Err(verify_backup_failed());
        }
    }
    Ok(manifest)
}

pub(super) fn remove_backup(root: &Path, migration_id: &str) {
    if !is_migration_id(migration_id) {
        return;
    }
    let _ = fs::remove_dir_all(backup_dir(root, migration_id));
    let _ = fs::remove_dir(root.join(super::journal::BACKUP_ROOT_DIR));
}
