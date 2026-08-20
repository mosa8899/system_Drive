//! Driver desktop shell: only native plugin registration lives in this crate.

use tauri::Manager;

/// Starts the driver shell with secure session and authenticated socket support.
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_websocket::init())
        .setup(|application| {
            let salt_path = application
                .path()
                .app_local_data_dir()?
                .join("system_drive_driver_stronghold_salt.txt");
            application
                .handle()
                .plugin(tauri_plugin_stronghold::Builder::with_argon2(&salt_path).build())?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("driver desktop application failed to start");
}
