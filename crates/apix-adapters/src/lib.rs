//! Infrastructure adapters for APIX: YAML workspace, SQLite history, blob files and HTTP transport.

pub mod blob;
pub mod cleanup;
pub mod dynamic;
pub mod http;
pub mod ids;
pub mod import;
pub mod keychain;
pub mod sqlite;
pub mod workspace;

use std::path::PathBuf;
use std::sync::Arc;

use apix_core::adapters::SystemClock;
use apix_core::application::Application;
use apix_core::domain::{AppError, KeychainPort};
use apix_core::ports::{ApplicationDeps, LifecycleGuard};

use crate::blob::FileBlobStore;
use crate::cleanup::{run_startup_cleanup, CleanupReport};
use crate::dynamic::SystemDynamicValues;
use crate::http::ReqwestTransport;
use crate::ids::UuidGenerator;
use crate::keychain::KeyringKeychain;
use crate::sqlite::SqliteHistoryRepository;
use crate::workspace::v2::{V2DataModelWorkspacePort, V2EndpointWorkspacePort};
use crate::workspace::FileWorkspaceRepository;

/// Application service plus the structured report of the startup cleanup pass.
pub struct ComposedApplication {
    pub application: Application,
    pub startup_report: CleanupReport,
}

/// Compose the application service and return the startup cleanup report for diagnostics/tests.
/// Layout: YAML truth source at `<workspace_root>/`, state at `<workspace_root>/.apix/`.
/// Startup cleanup failures are reported, never fatal; the instance lock (when acquired) is kept
/// alive for the lifetime of the returned application.
pub fn compose_with_report(workspace_root: PathBuf) -> Result<ComposedApplication, AppError> {
    compose_with_report_and_keychain(workspace_root, Arc::new(KeyringKeychain::new()))
}

/// Compose the application with an injected keychain port (used by tests and alternative hosts).
pub fn compose_with_report_and_keychain(
    workspace_root: PathBuf,
    keychain: Arc<dyn KeychainPort>,
) -> Result<ComposedApplication, AppError> {
    let ids = Arc::new(UuidGenerator);
    let state_root = workspace_root.join(".apix");
    let endpoint_port = Arc::new(V2EndpointWorkspacePort::new(workspace_root.clone()));
    let datamodel_port = Arc::new(V2DataModelWorkspacePort::new(workspace_root.clone()));
    let workspace = Arc::new(FileWorkspaceRepository::new(
        workspace_root.clone(),
        ids.clone(),
    ));
    let history = Arc::new(SqliteHistoryRepository::open(
        state_root.join("apix.sqlite3"),
    )?);
    let blobs = Arc::new(FileBlobStore::new(state_root.join("blobs"))?);
    let cleanup = run_startup_cleanup(&workspace_root, history.as_ref());
    let transport = Arc::new(ReqwestTransport::new()?);
    let lifecycle_guard = cleanup
        .instance_lock
        .map(|lock| Arc::new(lock) as Arc<dyn LifecycleGuard>);
    let application = Application::new(ApplicationDeps {
        clock: Arc::new(SystemClock),
        ids,
        workspace,
        history,
        blobs,
        transport,
        keychain,
        dynamic: Arc::new(SystemDynamicValues),
        import_parser: Arc::new(crate::import::UnifiedImportParser),
        lifecycle_guard,
    })
    .with_endpoint_port(endpoint_port)
    .with_datamodel_port(datamodel_port);
    Ok(ComposedApplication {
        application,
        startup_report: cleanup.report,
    })
}

/// Compose the application service for one local workspace root, discarding the cleanup report.
pub fn compose(workspace_root: PathBuf) -> Result<Application, AppError> {
    Ok(compose_with_report(workspace_root)?.application)
}

/// Compose the application with an injected keychain port, discarding the cleanup report.
pub fn compose_with_keychain(
    workspace_root: PathBuf,
    keychain: Arc<dyn KeychainPort>,
) -> Result<Application, AppError> {
    Ok(compose_with_report_and_keychain(workspace_root, keychain)?.application)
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
        assert!(workspace_root.join(".apix").join("instance.lock").exists());
        assert!(!workspace_root.join("apix.yaml").exists());
    }
}
