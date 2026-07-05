use axum::Router as AxumRouter;
use axum::{
    extract::Request,
    middleware::{self, Next},
};
use loco_rs::{
    app::{AppContext, Hooks, Initializer},
    boot::{BootResult, StartMode},
    controller::{middleware::MiddlewareLayer, AppRoutes},
    config::Config,
    environment::Environment,
    task::Tasks,
    Result,
};
use std::path::PathBuf;
use std::time::Instant;

use crate::{
    controllers,
    infrastructure::sqlite::apply_runtime_sqlite_pragmas,
};

pub struct App;

struct DevelopmentRequestLogger;

#[async_trait::async_trait]
impl Hooks for App {
    fn app_name() -> &'static str {
        env!("CARGO_CRATE_NAME")
    }

    async fn load_config(environment: &Environment) -> Result<Config> {
        let config_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config");
        Config::from_folder(environment, &config_path)
    }

    async fn boot(mode: StartMode, environment: &Environment, config: loco_rs::config::Config) -> Result<BootResult> {
        let boot = loco_rs::boot::create_app::<Self, ride_backend_migration::Migrator>(mode, environment, config).await?;
        if let Err(err) = apply_runtime_sqlite_pragmas(&boot.app_context.db).await {
            tracing::warn!(error = %err, "failed to apply sqlite pragmas");
        }
        Ok(boot)
    }

    async fn before_routes(_ctx: &AppContext) -> Result<AxumRouter<AppContext>> {
        Ok(AxumRouter::new())
    }

    fn routes(_ctx: &AppContext) -> AppRoutes {
        AppRoutes::with_default_routes()
            .prefix("api/v1")
            .add_route(controllers::health_controller::routes())
            .add_route(controllers::auth_controller::routes())
    }

    fn middlewares(ctx: &AppContext) -> Vec<Box<dyn MiddlewareLayer>> {
        let mut middlewares = loco_rs::controller::middleware::default_middleware_stack(ctx);

        if matches!(ctx.environment, Environment::Development | Environment::Test) {
            middlewares.push(Box::new(DevelopmentRequestLogger));
        }

        middlewares
    }

    async fn after_routes(router: AxumRouter, _ctx: &AppContext) -> Result<AxumRouter> {
        Ok(router)
    }

    async fn initializers(_ctx: &AppContext) -> Result<Vec<Box<dyn Initializer>>> {
        Ok(vec![])
    }

    async fn before_run(_app_context: &AppContext) -> Result<()> {
        Ok(())
    }

    async fn connect_workers(_ctx: &AppContext, _queue: &loco_rs::bgworker::Queue) -> Result<()> {
        Ok(())
    }

    fn register_tasks(_tasks: &mut Tasks) {}

    async fn truncate(ctx: &AppContext) -> Result<()> {
        use sea_orm::ConnectionTrait;

        let statements = [
            "DELETE FROM refresh_tokens;",
            "DELETE FROM setting_audit_log;",
            "DELETE FROM system_settings;",
            "DELETE FROM users;",
        ];

        for statement in statements {
            ctx.db.execute_unprepared(statement).await?;
        }

        Ok(())
    }

    async fn seed(_ctx: &AppContext, _path: &std::path::Path) -> Result<()> {
        Ok(())
    }

    async fn on_shutdown(_ctx: &AppContext) {}
}

#[async_trait::async_trait]
impl MiddlewareLayer for DevelopmentRequestLogger {
    fn name(&self) -> &'static str {
        "development_request_logger"
    }

    fn config(&self) -> serde_json::Result<serde_json::Value> {
        Ok(serde_json::json!({
            "enable": true,
            "mode": "development"
        }))
    }

    fn apply(&self, app: AxumRouter<AppContext>) -> Result<AxumRouter<AppContext>> {
        Ok(app.layer(middleware::from_fn(
            |request: Request, next: Next| async move {
                let method = request.method().clone();
                let uri = request.uri().clone();
                let started_at = Instant::now();

                let response = next.run(request).await;
                let elapsed_ms = started_at.elapsed().as_millis();
                let status = response.status();

                if status.is_server_error() {
                    eprintln!(
                        "request failed: method={} uri={} status={} elapsed_ms={}",
                        method,
                        uri,
                        status.as_u16(),
                        elapsed_ms
                    );
                } else {
                    println!(
                        "request completed: method={} uri={} status={} elapsed_ms={}",
                        method,
                        uri,
                        status.as_u16(),
                        elapsed_ms
                    );
                }

                response
            },
        )))
    }
}
