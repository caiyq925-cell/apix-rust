fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "health_check",
            "workspace_open",
            "request_load",
            "request_save",
            "request_execute",
            "request_cancel",
            "history_list",
            "execution_read_body",
        ]),
    ))
    .expect("unable to build the desktop command permissions");
}
