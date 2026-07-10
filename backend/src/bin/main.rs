//! system-drive-backend binary entrypoint.
use loco_rs::cli;
use system_drive_backend::app::App;
use system_drive_migration::Migrator;

#[tokio::main]
async fn main() -> loco_rs::Result<()> {
    cli::main::<App, Migrator>().await
}
