#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::Manager;

/// Registers only the plugins required by the admin desktop shell.
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_websocket::init())
        .setup(|app| {
            // Stronghold 2.x exposes a Builder instead of the removed init()
            // helper. The app-local salt keeps the password-derived key stable
            // across restarts without exposing the dashboard session secret.
            let salt_path = app
                .path()
                .app_local_data_dir()
                .expect("could not resolve admin app local data directory")
                .join("stronghold-salt.bin");
            app.handle().plugin(
                tauri_plugin_stronghold::Builder::with_argon2(&salt_path).build(),
            )?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running System Drive admin dashboard");
}
