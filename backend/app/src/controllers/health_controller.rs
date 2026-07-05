use axum::{routing::get, Json};
use loco_rs::controller::Routes;

use crate::views::auth::{ApiEnvelope, HealthResponse};

pub fn routes() -> Routes {
    Routes::new().add("/health/ready", get(ready))
}

async fn ready() -> Json<ApiEnvelope<HealthResponse>> {
    Json(ApiEnvelope {
        data: HealthResponse {
            status: "ok",
            database: "ready",
            mode: "sqlite-wal",
        },
    })
}

