//! Customer desktop shell: plugin registration only; API policy remains remote.

use tauri::Manager;

/// Starts the customer application with the minimum native capabilities required
/// by its secure-session and realtime adapters.
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_websocket::init())
        .setup(|application| {
            let salt_path = application
                .path()
                .app_local_data_dir()?
                .join("system_drive_customer_stronghold_salt.txt");
            application
                .handle()
                .plugin(tauri_plugin_stronghold::Builder::with_argon2(&salt_path).build())?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("customer desktop application failed to start");
}
