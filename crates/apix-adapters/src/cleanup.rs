//! Startup cleanup and app-data level instance locking.
//!
//! Destructive cleanup (stale `.tmp` files and unreferenced response blobs) only runs when the
//! current process exclusively holds the non-blocking instance lock `<workspace>/.apix/instance.lock`
//! for its whole lifetime. If the lock is busy, another APIX instance is active and the cleanup
//! is skipped; normal reads/writes are unaffected. Cleanup failures never prevent startup: they
//! are collected in [`CleanupReport::errors`] and surfaced to diagnostics by the host.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use apix_core::domain::AppError;
use apix_core::ports::LifecycleGuard;

use crate::sqlite::SqliteHistoryRepository;
use crate::workspace::{collect_app_temp_files, is_app_blob_file_name};

/// Non-blocking exclusive instance lock held for the lifetime of the application service.
pub struct InstanceLock {
    _file: std::fs::File,
}

impl LifecycleGuard for InstanceLock {}

impl InstanceLock {
    /// Attempts to take the app-data instance lock without waiting. `Ok(None)` means another
    /// live instance already holds it; `Err` means the lock file could not be opened/locked.
    pub fn try_acquire(state_root: &Path) -> Result<Option<Self>, AppError> {
        std::fs::create_dir_all(state_root)
            .map_err(|_| AppError::storage("Failed to create state directory"))?;
        let path = state_root.join("instance.lock");
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|_| AppError::storage("Failed to open instance lock file"))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Self { _file: file })),
            Err(std::fs::TryLockError::WouldBlock) => Ok(None),
            Err(std::fs::TryLockError::Error(_)) => {
                Err(AppError::storage("Failed to lock instance lock file"))
            }
        }
    }
}

/// Source of blob references that are still referenced by persisted history.
pub trait BlobReferenceIndex {
    fn referenced_blob_refs(&self) -> Result<BTreeSet<String>, AppError>;
}

impl BlobReferenceIndex for SqliteHistoryRepository {
    fn referenced_blob_refs(&self) -> Result<BTreeSet<String>, AppError> {
        SqliteHistoryRepository::referenced_blob_refs(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InstanceLockState {
    #[default]
    NotAttempted,
    Acquired,
    Busy,
    Error,
}

/// Structured result of one startup cleanup pass. Safe to repeat; a second pass removes nothing.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CleanupReport {
    pub instance_lock: InstanceLockState,
    pub scanned_roots: Vec<PathBuf>,
    pub removed_temp_files: Vec<PathBuf>,
    pub removed_orphan_blobs: Vec<String>,
    pub errors: Vec<String>,
}

pub struct StartupCleanupOutcome {
    pub report: CleanupReport,
    /// Present only when this call acquired the instance lock; the caller must keep it alive
    /// (for example in `ApplicationDeps::lifecycle_guard`) to block other instances' cleanup.
    pub instance_lock: Option<InstanceLock>,
}

/// Runs one startup cleanup pass.
///
/// Trigger point: called from [`crate::compose_with_report`] while composing the application
/// service (desktop host startup and every test composition). Cleanup scans the workspace and
/// app-data roots for files matching this application's atomic-write temp pattern, and removes
/// response blobs under `<workspace>/.apix/blobs/executions/` that no SQLite history row
/// references. Non-matching files are never touched.
pub fn run_startup_cleanup(
    workspace_root: &Path,
    references: &dyn BlobReferenceIndex,
) -> StartupCleanupOutcome {
    let state_root = workspace_root.join(".apix");
    let mut report = CleanupReport::default();
    let instance_lock = match InstanceLock::try_acquire(&state_root) {
        Ok(Some(lock)) => {
            report.instance_lock = InstanceLockState::Acquired;
            lock
        }
        Ok(None) => {
            report.instance_lock = InstanceLockState::Busy;
            return StartupCleanupOutcome {
                report,
                instance_lock: None,
            };
        }
        Err(error) => {
            report.instance_lock = InstanceLockState::Error;
            report
                .errors
                .push(format!("instance lock unavailable: {}", error.message));
            return StartupCleanupOutcome {
                report,
                instance_lock: None,
            };
        }
    };

    let roots = scan_roots(workspace_root);
    report.scanned_roots = roots.clone();
    for root in &roots {
        cleanup_temp_files(root, &mut report);
    }
    cleanup_orphan_blobs(&state_root, references, &mut report);
    StartupCleanupOutcome {
        report,
        instance_lock: Some(instance_lock),
    }
}

fn scan_roots(workspace_root: &Path) -> Vec<PathBuf> {
    let mut roots = vec![workspace_root.to_path_buf()];
    if workspace_root.file_name().and_then(|name| name.to_str()) == Some("workspace") {
        if let Some(parent) = workspace_root.parent() {
            if !parent.as_os_str().is_empty() && !roots.iter().any(|root| root == parent) {
                roots.push(parent.to_path_buf());
            }
        }
    }
    roots
}

fn cleanup_temp_files(root: &Path, report: &mut CleanupReport) {
    for path in collect_app_temp_files(root) {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("unknown")
            .to_owned();
        match std::fs::remove_file(&path) {
            Ok(()) => report.removed_temp_files.push(path),
            Err(_) => report
                .errors
                .push(format!("stale temp file could not be removed: {name}")),
        }
    }
}

fn cleanup_orphan_blobs(
    state_root: &Path,
    references: &dyn BlobReferenceIndex,
    report: &mut CleanupReport,
) {
    // Determine references first. If history cannot be read, never delete any blob.
    let referenced = match references.referenced_blob_refs() {
        Ok(referenced) => referenced,
        Err(error) => {
            report.errors.push(format!(
                "history blob references unavailable: {}",
                error.message
            ));
            return;
        }
    };
    let executions_dir = state_root.join("blobs").join("executions");
    let entries = match std::fs::read_dir(&executions_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(_) => {
            report
                .errors
                .push("blob directory could not be read".to_owned());
            return;
        }
    };
    let mut candidates: Vec<String> = Vec::new();
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_file() || file_type.is_symlink() {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if is_app_blob_file_name(name) {
            candidates.push(name.to_owned());
        }
    }
    candidates.sort();
    for name in candidates {
        let blob_ref = format!("executions/{name}");
        if referenced.contains(&blob_ref) {
            continue;
        }
        match std::fs::remove_file(executions_dir.join(&name)) {
            Ok(()) => report.removed_orphan_blobs.push(blob_ref),
            Err(_) => report
                .errors
                .push(format!("orphan blob could not be removed: {name}")),
        }
    }
}
