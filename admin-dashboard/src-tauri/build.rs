fn main() {
    let current_dir = std::env::current_dir().expect("failed to resolve the build working directory");

    if !current_dir.join("tauri.conf.json").exists() {
        let nested_src_tauri = current_dir.join("src-tauri");
        if nested_src_tauri.join("tauri.conf.json").exists() {
            std::env::set_current_dir(&nested_src_tauri)
                .expect("failed to switch into the nested src-tauri directory");
        }
    }

    tauri_build::build()
}
