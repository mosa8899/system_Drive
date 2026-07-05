#[tokio::main]
async fn main() -> loco_rs::Result<()> {
    if std::env::args_os().nth(1).is_some() {
        loco_rs::cli::main::<ride_backend_app::app::App, ride_backend_migration::Migrator>().await
    } else {
        ride_backend_app::run().await
    }
}
