//! Authenticated REST handlers for native notification device registration.

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    response::IntoResponse,
    Json,
};
use loco_rs::app::AppContext;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    controllers::{
        auth::authentication_security_and_password_recovery as security, error::StandardError,
    },
    domain::push_device_registration_policy as policy,
};

/// Wire payload for `notifications.registerPushDevice`.
#[derive(Debug, Deserialize)]
pub(crate) struct PushDeviceRegistrationRequest {
    platform: String,
    provider: String,
    device_token: String,
    locale: String,
    #[serde(default)]
    device_name: Option<String>,
    #[serde(default)]
    app_version: Option<String>,
}
/// Canonical successful REST envelope.
#[derive(Debug, Serialize)]
struct ApiEnvelope<T> {
    data: T,
    request_id: String,
}

/// `POST /api/v1/me/push-devices`.
pub(crate) async fn register(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<PushDeviceRegistrationRequest>,
) -> Result<impl IntoResponse, StandardError> {
    let actor = security::authenticated_user(&ctx, &headers).await?;
    let device = policy::register(
        &ctx.db,
        policy::PushDeviceRegistrationInput {
            user_id: &actor.id,
            platform: &body.platform,
            provider: &body.provider,
            token: &body.device_token,
            locale: &body.locale,
            device_name: body.device_name.as_deref(),
            app_version: body.app_version.as_deref(),
        },
    )
    .await?;
    Ok(Json(envelope(device)))
}
/// `DELETE /api/v1/me/push-devices/{device_id}`.
pub(crate) async fn disable(
    Path(device_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    let actor = security::authenticated_user(&ctx, &headers).await?;
    policy::disable(&ctx.db, &actor.id, &device_id).await?;
    Ok(Json(envelope(
        serde_json::json!({ "device_id": device_id }),
    )))
}
/// Adds the request identifier mandated by the transport contract.
fn envelope<T: Serialize>(data: T) -> ApiEnvelope<T> {
    ApiEnvelope {
        data,
        request_id: Uuid::new_v4().to_string(),
    }
}
