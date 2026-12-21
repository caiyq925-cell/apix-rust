use apix_core::{adapters::SystemClock, application, contract::HealthResponse};

/// The desktop command maps a kernel use case into a versioned IPC response.
#[tauri::command]
fn health_check() -> HealthResponse {
    application::health(&SystemClock).into()
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![health_check])
        .run(tauri::generate_context!())
        .expect("APIX desktop failed to start");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_command_matches_generated_client_name() {
        assert_eq!(
            apix_core::contract::HEALTH_CHECK_COMMAND,
            stringify!(health_check)
        );
    }

    #[test]
    fn health_command_returns_kernel_response() {
        let response = health_check();
        assert_eq!(response.status, apix_core::contract::HealthStatus::Ready);
        assert_eq!(
            response.contract_version,
            apix_core::contract::IPC_CONTRACT_VERSION
        );
        assert!(response.timestamp.ends_with('Z'));
    }
}
