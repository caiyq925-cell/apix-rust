//! Migration journal (`phase=applying|committed`) and shared path/ID validation for the
//! six-step v1 → v2 migration.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use apix_core::domain::{is_safe_local_id, sha256_hex, AppError, FieldIssue};

use super::super::lock::{acquire_workspace_lock, DEFAULT_LOCK_TIMEOUT};
use super::backup;
use serde::{Deserialize, Serialize};

pub const MIGRATION_STATE_DIR: &str = ".apix/migration";
pub const MIGRATION_JOURNAL_FILE: &str = "journal.json";
pub const BACKUP_ROOT_DIR: &str = "backups";
pub const BACKUP_MANIFEST_FILE: &str = "manifest.json";
pub const JOURNAL_VERSION: u32 = 1;
pub const COMMIT_FILE: &str = "apix.yaml";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MigrationJournalPhase {
    Applying,
    Committed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JournalFileEntry {
    pub path: String,
    pub sha256: String,
}

/// Journal written before the atomic replace starts and updated to `committed` after the root
/// `apix.yaml` commit point is verified. The backup directory is never referenced by arbitrary
/// paths: backup/staging locations are derived from the validated migration id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MigrationJournal {
    pub version: u32,
    pub migration_id: String,
    pub phase: MigrationJournalPhase,
    pub workspace_id: String,
    pub backup_dir: String,
    pub staging_dir: String,
    pub commit_file: String,
    pub commit_sha256: String,
    pub files: Vec<JournalFileEntry>,
}

pub fn is_migration_id(value: &str) -> bool {
    value.len() == 32
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

pub fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Relative workspace asset path safe for backup/staging/root writes: forward-slash separated
/// plain components only, never absolute, `..`, `.`, backslashes, NUL or dot-prefixed runtime dirs.
pub(super) fn is_safe_relative_path(path: &str) -> bool {
    if path.is_empty()
        || path.starts_with('/')
        || path.contains('\\')
        || path.contains('\0')
        || path.starts_with(".apix/")
        || path.starts_with("backups/")
        || path == BACKUP_ROOT_DIR
        || path == ".apix"
    {
        return false;
    }
    path.split('/').all(|part| {
        !part.is_empty()
            && part != "."
            && part != ".."
            && !part.starts_with('.')
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    })
}

pub(super) fn backup_dir_relative(migration_id: &str) -> String {
    format!("{BACKUP_ROOT_DIR}/v1-{migration_id}")
}

pub(super) fn staging_dir_relative(migration_id: &str) -> String {
    format!("{MIGRATION_STATE_DIR}/{migration_id}/staging")
}

pub(super) fn journal_path(root: &Path) -> PathBuf {
    root.join(MIGRATION_STATE_DIR).join(MIGRATION_JOURNAL_FILE)
}

pub(super) fn backup_dir(root: &Path, migration_id: &str) -> PathBuf {
    root.join(BACKUP_ROOT_DIR)
        .join(format!("v1-{migration_id}"))
}

pub(super) fn staging_dir(root: &Path, migration_id: &str) -> PathBuf {
    root.join(MIGRATION_STATE_DIR)
        .join(migration_id)
        .join("staging")
}

pub(super) fn migration_run_dir(root: &Path, migration_id: &str) -> PathBuf {
    root.join(MIGRATION_STATE_DIR).join(migration_id)
}

pub(super) fn invalid_journal() -> AppError {
    AppError::storage("Workspace migration journal is invalid")
}

impl MigrationJournal {
    pub fn validate(&self) -> Result<(), AppError> {
        let invalid = invalid_journal;
        if self.version != JOURNAL_VERSION
            || !is_migration_id(&self.migration_id)
            || !is_safe_local_id(&self.workspace_id)
            || self.backup_dir != backup_dir_relative(&self.migration_id)
            || self.staging_dir != staging_dir_relative(&self.migration_id)
            || self.commit_file != COMMIT_FILE
            || !is_sha256_hex(&self.commit_sha256)
            || self.files.is_empty()
        {
            return Err(invalid());
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut commit_seen = false;
        for entry in &self.files {
            if !is_safe_relative_path(&entry.path)
                || !is_sha256_hex(&entry.sha256)
                || !seen.insert(entry.path.as_str())
            {
                return Err(invalid());
            }
            if entry.path == self.commit_file {
                if entry.sha256 != self.commit_sha256 {
                    return Err(invalid());
                }
                commit_seen = true;
            }
        }
        if seen.contains(BACKUP_MANIFEST_FILE) || !commit_seen {
            return Err(invalid());
        }
        Ok(())
    }

    pub(super) fn read(root: &Path) -> Result<Option<Self>, AppError> {
        let path = journal_path(root);
        let raw = match fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(invalid_journal()),
        };
        let journal: Self = serde_json::from_str(&raw).map_err(|_| invalid_journal())?;
        journal.validate()?;
        Ok(Some(journal))
    }

    pub(super) fn write(&self, root: &Path) -> Result<(), AppError> {
        self.validate()?;
        let bytes = serde_json::to_vec_pretty(self)
            .map_err(|_| AppError::storage("Failed to encode workspace migration journal"))?;
        super::super::atomic_write(&journal_path(root), &bytes)
            .map_err(|_| AppError::storage("Failed to write workspace migration journal"))
    }

    pub(super) fn remove(root: &Path) -> Result<(), AppError> {
        match fs::remove_file(journal_path(root)) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(AppError::storage(
                "Failed to clear workspace migration journal",
            )),
        }
    }
}

pub(super) fn cleanup_stale_temp_files(root: &Path) {
    for path in super::super::collect_app_temp_files(root) {
        let _ = fs::remove_file(path);
    }
}

pub(super) fn cleanup_run_dir(root: &Path, migration_id: &str) {
    let _ = fs::remove_dir_all(staging_dir(root, migration_id));
    let _ = fs::remove_dir(migration_run_dir(root, migration_id));
    let _ = fs::remove_dir(root.join(MIGRATION_STATE_DIR));
}

pub(super) fn invalid_migration_id_error() -> AppError {
    AppError::validation(
        "Invalid migration id",
        vec![FieldIssue::new(
            "migrationId",
            "Migration id must be 32 lowercase hexadecimal characters",
        )],
    )
}

pub(super) fn cleanup_staging_and_journal(root: &Path, migration_id: &str) {
    cleanup_run_dir(root, migration_id);
    let _ = MigrationJournal::remove(root);
    let _ = fs::remove_dir(root.join(MIGRATION_STATE_DIR));
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MigrationResumeOutcome {
    NothingToResume,
    RolledBack { migration_id: String },
    CleanedCommitted { migration_id: String },
}

fn is_commit_point(root: &Path, journal: &MigrationJournal) -> Result<bool, AppError> {
    match fs::read(root.join(&journal.commit_file)) {
        Ok(bytes) => Ok(sha256_hex(&bytes) == journal.commit_sha256),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(AppError::storage("Failed to read workspace file")),
    }
}

/// Reads the journal under the workspace lock and resolves an interrupted migration: before the
/// `apix.yaml` commit point the original v1 files are restored from the verified backup; after the
/// commit point only staging/journal artifacts are cleaned. The backup directory is retained.
pub fn resume_migration(root: &Path) -> Result<MigrationResumeOutcome, AppError> {
    let process_lock = Mutex::new(());
    let _guard = acquire_workspace_lock(root, &process_lock, DEFAULT_LOCK_TIMEOUT)?;
    cleanup_stale_temp_files(root);
    let Some(journal) = MigrationJournal::read(root)? else {
        return Ok(MigrationResumeOutcome::NothingToResume);
    };
    let committed =
        journal.phase == MigrationJournalPhase::Committed || is_commit_point(root, &journal)?;
    if committed {
        cleanup_staging_and_journal(root, &journal.migration_id);
        Ok(MigrationResumeOutcome::CleanedCommitted {
            migration_id: journal.migration_id,
        })
    } else {
        backup::restore_from_backup(root, &journal.migration_id, Some(&journal.files))?;
        cleanup_staging_and_journal(root, &journal.migration_id);
        Ok(MigrationResumeOutcome::RolledBack {
            migration_id: journal.migration_id,
        })
    }
}

/// Offline rollback from the hash-verified backup created by `migrate_workspace_v1_to_v2`.
/// Restores and verifies every original v1 file, then clears the journal/staging while keeping
/// the backup archive for repeatable rollback.
pub fn rollback_migration(root: &Path, migration_id: &str) -> Result<(), AppError> {
    if !is_migration_id(migration_id) {
        return Err(invalid_migration_id_error());
    }
    let process_lock = Mutex::new(());
    let _guard = acquire_workspace_lock(root, &process_lock, DEFAULT_LOCK_TIMEOUT)?;
    cleanup_stale_temp_files(root);
    let journal = MigrationJournal::read(root)?;
    if let Some(journal) = &journal {
        if journal.migration_id != migration_id {
            return Err(AppError::storage(
                "Another workspace migration is in progress",
            ));
        }
    }
    let target_files = journal.as_ref().map(|journal| journal.files.as_slice());
    backup::restore_from_backup(root, migration_id, target_files)?;
    cleanup_run_dir(root, migration_id);
    if journal.is_some() {
        MigrationJournal::remove(root)?;
    }
    let _ = fs::remove_dir(root.join(MIGRATION_STATE_DIR));
    Ok(())
}
