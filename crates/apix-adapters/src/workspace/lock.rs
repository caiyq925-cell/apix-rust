//! Cross-process workspace OS lock shared by the v1 repository and the v2 migration framework.

use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use apix_core::domain::AppError;

/// Production default wait for the cross-process workspace OS lock.
pub const DEFAULT_LOCK_TIMEOUT: Duration = Duration::from_secs(2);
const LOCK_POLL_INTERVAL: Duration = Duration::from_millis(10);

/// Guard holding the in-process mutex and the cross-process OS lock on
/// `<workspace_root>/.apix/workspace.lock`. Dropping it releases the OS lock; process exit or
/// crash releases it automatically because the OS closes the file handle.
pub struct WorkspaceLockGuard<'a> {
    _process: std::sync::MutexGuard<'a, ()>,
    _file: fs::File,
}

/// Acquires the workspace write lock: first serializes with other tasks in this process,
/// then takes the OS-level exclusive lock with the configured timeout. Error messages and
/// timeout semantics are identical to the original repository API.
pub fn acquire_workspace_lock<'a>(
    root: &Path,
    process_lock: &'a Mutex<()>,
    timeout: Duration,
) -> Result<WorkspaceLockGuard<'a>, AppError> {
    let process_guard = process_lock
        .lock()
        .map_err(|_| AppError::storage("Workspace lock is unavailable"))?;
    let file = acquire_os_lock(root, timeout)?;
    Ok(WorkspaceLockGuard {
        _process: process_guard,
        _file: file,
    })
}

fn acquire_os_lock(root: &Path, timeout: Duration) -> Result<fs::File, AppError> {
    let state_dir = root.join(".apix");
    fs::create_dir_all(&state_dir)
        .map_err(|_| AppError::storage("Failed to create workspace state directory"))?;
    let lock_path = state_dir.join("workspace.lock");
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .map_err(|_| AppError::storage("Failed to open workspace lock file"))?;
    let started = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(fs::TryLockError::WouldBlock) => {
                let elapsed = started.elapsed();
                if elapsed >= timeout {
                    return Err(AppError::workspace_locked());
                }
                let remaining = timeout.saturating_sub(elapsed);
                std::thread::sleep(LOCK_POLL_INTERVAL.min(remaining));
            }
            Err(fs::TryLockError::Error(_)) => {
                return Err(AppError::storage("Failed to lock workspace"));
            }
        }
    }
}
