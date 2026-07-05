use axum::{extract::State, routing::post, Json};
use loco_rs::controller::Routes;

use crate::{
    domain::auth_service,
    error::AppError,
    views::auth::{ApiEnvelope, LoginRequest, LoginResponse, LogoutRequest, RefreshRequest, RefreshResponse},
};

pub fn routes() -> Routes {
    Routes::new()
        .add("/auth/login", post(login))
        .add("/auth/refresh", post(refresh))
        .add("/auth/logout", post(logout))
}

async fn login(
    State(ctx): State<loco_rs::app::AppContext>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<ApiEnvelope<LoginResponse>>, AppError> {
    let response = auth_service::login(&ctx, payload).await?;
    Ok(Json(ApiEnvelope { data: response }))
}

async fn refresh(
    State(ctx): State<loco_rs::app::AppContext>,
    Json(payload): Json<RefreshRequest>,
) -> Result<Json<ApiEnvelope<RefreshResponse>>, AppError> {
    let response = auth_service::refresh(&ctx, payload).await?;
    Ok(Json(ApiEnvelope { data: response }))
}

async fn logout(
    State(ctx): State<loco_rs::app::AppContext>,
    Json(payload): Json<LogoutRequest>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, AppError> {
    auth_service::logout(&ctx, payload).await?;
    Ok(Json(ApiEnvelope {
        data: serde_json::json!({ "logged_out": true }),
    }))
}
