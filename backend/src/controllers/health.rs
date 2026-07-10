use axum::{extract::State, http::StatusCode, response::Json};
use loco_rs::app::AppContext;
use serde::Serialize;

use crate::runtime::RuntimeState;

#[derive(Serialize)]
pub struct HealthStatus {
    pub status: String,
    pub version: String,
}

pub async fn live() -> Json<HealthStatus> {
    Json(HealthStatus {
        status: "live".into(),
        version: "0.1.0".into(),
    })
}

pub async fn ready(State(ctx): State<AppContext>) -> (StatusCode, Json<HealthStatus>) {
    let ready = ctx
        .shared_store
        .get::<RuntimeState>()
        .is_some_and(|runtime| runtime.is_ready());
    let status = if ready { "ready" } else { "starting" };
    let code = if ready {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (
        code,
        Json(HealthStatus {
            status: status.into(),
            version: "0.1.0".into(),
        }),
    )
}
