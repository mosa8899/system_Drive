//! system-drive-backend binary entrypoint.
use std::path::Path;

use loco_rs::cli;
use system_drive_backend::app::App;
use system_drive_migration::Migrator;

fn load_env_file(path: impl AsRef<Path>) -> Result<(), dotenvy::Error> {
    // Runtime-injected environment values (for example from a service manager
    // or an isolated integration test) must take precedence over local defaults.
    dotenvy::from_path(path)?;
    Ok(())
}

#[tokio::main]
async fn main() -> loco_rs::Result<()> {
    let env_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".env");
    let _ = load_env_file(&env_path);
    cli::main::<App, Migrator>().await
}

#[cfg(test)]
mod tests {
    use super::load_env_file;
    use serial_test::serial;
    use std::{env, fs};
    use tempfile::tempdir;

    #[test]
    #[serial]
    fn loads_variables_from_an_explicit_dotenv_file_path() {
        let dir = tempdir().expect("tempdir");
        let dotenv_path = dir.path().join(".env");
        fs::write(
            &dotenv_path,
            "DOTENVY_TEST_BACKEND_KEY=loaded\nDOTENVY_TEST_BACKEND_SECRET=loaded_secret\n",
        )
        .expect("write dotenv file");

        let key = "DOTENVY_TEST_BACKEND_KEY";
        let secret = "DOTENVY_TEST_BACKEND_SECRET";
        let previous_key = env::var(key).ok();
        let previous_secret = env::var(secret).ok();

        env::remove_var(key);
        env::remove_var(secret);

        load_env_file(&dotenv_path).expect("load dotenv file");

        assert_eq!(env::var(key).expect("loaded key"), "loaded");
        assert_eq!(env::var(secret).expect("loaded secret"), "loaded_secret");

        match previous_key {
            Some(value) => env::set_var(key, value),
            None => env::remove_var(key),
        }

        match previous_secret {
            Some(value) => env::set_var(secret, value),
            None => env::remove_var(secret),
        }
    }
}
