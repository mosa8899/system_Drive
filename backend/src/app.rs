use async_trait::async_trait;
use loco_rs::app::{AppContext, Hooks, Initializer};
use loco_rs::bgworker::Queue;
use loco_rs::boot::{create_app, BootResult, StartMode};
use loco_rs::config::Config;
use loco_rs::controller::AppRoutes;
use loco_rs::environment::Environment;
use loco_rs::task::Tasks;
use loco_rs::Result as LocoResult;
use std::path::Path;

use crate::{
    bootstrap::{BreakPolicyDefaultsInitializer, SuperAdminSeedInitializer},
    controllers::trip_conversation::TripEventHubInitializer,
    runtime::RuntimeStateInitializer,
};
use system_drive_migration::Migrator;

pub struct App;

#[async_trait]
impl Hooks for App {
    fn app_name() -> &'static str {
        "system-drive"
    }

    fn app_version() -> String {
        "0.1.0".into()
    }

    async fn boot(
        mode: StartMode,
        environment: &Environment,
        config: Config,
    ) -> LocoResult<BootResult> {
        create_app::<Self, Migrator>(mode, environment, config).await
    }

    async fn initializers(_ctx: &AppContext) -> LocoResult<Vec<Box<dyn Initializer>>> {
        Ok(vec![
            Box::new(SuperAdminSeedInitializer),
            Box::new(BreakPolicyDefaultsInitializer),
            Box::new(RuntimeStateInitializer),
            Box::new(TripEventHubInitializer),
        ])
    }

    fn routes(_ctx: &AppContext) -> AppRoutes {
        AppRoutes::with_default_routes().add_routes(crate::controllers::routes::all_routes())
    }

    async fn connect_workers(_ctx: &AppContext, _queue: &Queue) -> LocoResult<()> {
        Ok(())
    }

    fn register_tasks(_tasks: &mut Tasks) {}

    async fn truncate(_ctx: &AppContext) -> LocoResult<()> {
        Ok(())
    }

    async fn seed(_ctx: &AppContext, _path: &Path) -> LocoResult<()> {
        Ok(())
    }

    async fn before_run(_ctx: &AppContext) -> LocoResult<()> {
        Ok(())
    }
}
