//! Infrastructure adapters for APIX: YAML workspace, SQLite history, blob files and HTTP transport.

pub mod blob;
pub mod http;
pub mod ids;
pub mod sqlite;
pub mod workspace;

use std::path::PathBuf;
use std::sync::Arc;

use apix_core::adapters::SystemClock;
use apix_core::application::Application;
use apix_core::domain::AppError;
use apix_core::ports::ApplicationDeps;

use crate::blob::FileBlobStore;
use crate::http::ReqwestTransport;
use crate::ids::UuidGenerator;
use crate::sqlite::SqliteHistoryRepository;
use crate::workspace::FileWorkspaceRepository;

/// Compose the application service for one local workspace root.
/// Layout: YAML truth source at `<workspace_root>/`, state at `<workspace_root>/.apix/`.
pub fn compose(workspace_root: PathBuf) -> Result<Application, AppError> {
    let ids = Arc::new(UuidGenerator);
    let state_root = workspace_root.join(".apix");
    let workspace = Arc::new(FileWorkspaceRepository::new(workspace_root, ids.clone()));
    let history = Arc::new(SqliteHistoryRepository::open(
        state_root.join("apix.sqlite3"),
    )?);
    let blobs = Arc::new(FileBlobStore::new(state_root.join("blobs"))?);
    let transport = Arc::new(ReqwestTransport::new()?);
    Ok(Application::new(ApplicationDeps {
        clock: Arc::new(SystemClock),
        ids,
        workspace,
        history,
        blobs,
        transport,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn compose_creates_state_layout_without_touching_yaml_until_open() {
        let temp = TempDir::new().unwrap();
        let workspace_root = temp.path().join("workspace");
        let _app = compose(workspace_root.clone()).unwrap();
        assert!(workspace_root.join(".apix").join("apix.sqlite3").exists());
        assert!(workspace_root.join(".apix").join("blobs").exists());
    }
}
