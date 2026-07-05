pub mod app;
pub mod controllers;
pub mod domain;
pub mod error;
pub mod infrastructure;
pub mod views;

use loco_rs::{
    app::Hooks,
    boot::{start, ServeParams, StartMode},
    environment::Environment,
    Result,
};

use crate::app::App;

pub async fn run() -> Result<()> {
    let environment = std::env::var("LOCO_ENV")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(Environment::Development);
    let config = App::load_config(&environment).await?;
    let boot = App::boot(StartMode::ServerOnly, &environment, config).await?;
    let serve_params = ServeParams {
        port: boot.app_context.config.server.port,
        binding: boot.app_context.config.server.binding.clone(),
    };
    start::<App>(boot, serve_params, false).await
}
