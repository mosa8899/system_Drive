//! REST transport for trip-bound ratings and emergency actions.
//!
//! The domain policy owns membership and state validation.  This layer only
//! authenticates, shapes contract envelopes, and sends events after commit.

use std::collections::HashSet;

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
    domain::customer_trip_operational_actions_policy::{self as policy, PanicIncidentDto},
    ws::TripEventHub,
};

/// Request accepted for a post-completion customer rating.
#[derive(Debug, Deserialize)]
pub(crate) struct TripRatingRequest {
    rating: i32,
    #[serde(default)]
    comment: Option<String>,
}

/// Request accepted from either native app to activate an emergency incident.
#[derive(Debug, Deserialize)]
pub(crate) struct PanicCreateRequest {
    lat: f64,
    lng: f64,
    #[serde(default)]
    accuracy_m: Option<f64>,
}

/// Standard REST success envelope required by the shared contract.
#[derive(Debug, Serialize)]
struct ApiEnvelope<T> {
    data: T,
    request_id: String,
}

/// `POST /api/v1/customer/trips/{trip_id}/rating`.
pub(crate) async fn create_customer_rating(
    Path(trip_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<TripRatingRequest>,
) -> Result<impl IntoResponse, StandardError> {
    let actor = customer(&ctx, &headers).await?;
    policy::create_trip_rating(
        &ctx.db,
        &actor.id,
        &trip_id,
        body.rating,
        body.comment.as_deref(),
    )
    .await?;
    Ok(Json(envelope(serde_json::json!({ "trip_id": trip_id }))))
}

/// `POST /api/v1/customer/trips/{trip_id}/panic`.
pub(crate) async fn create_customer_panic(
    Path(trip_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<PanicCreateRequest>,
) -> Result<impl IntoResponse, StandardError> {
    let actor = customer(&ctx, &headers).await?;
    create_panic_response(&ctx, &actor, &trip_id, body).await
}

/// `POST /api/v1/driver/trips/{trip_id}/panic`.
pub(crate) async fn create_driver_panic(
    Path(trip_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<PanicCreateRequest>,
) -> Result<impl IntoResponse, StandardError> {
    let actor = security::authenticated_user(&ctx, &headers).await?;
    if actor.role != "driver" {
        return Err(StandardError::Forbidden("driver role required".into()));
    }
    create_panic_response(&ctx, &actor, &trip_id, body).await
}

/// Applies the shared panic creation policy and broadcasts only to trip participants.
async fn create_panic_response(
    ctx: &AppContext,
    actor: &security::AuthenticatedUser,
    trip_id: &str,
    body: PanicCreateRequest,
) -> Result<impl IntoResponse, StandardError> {
    let outcome = policy::create_panic_incident(
        &ctx.db,
        &actor.id,
        &actor.role,
        trip_id,
        body.lat,
        body.lng,
        body.accuracy_m,
    )
    .await?;
    publish_panic_event(ctx, trip_id, &outcome.incident, outcome.recipients);
    Ok(Json(envelope(outcome.incident)))
}

/// Retrieves and validates a customer role from the bearer token.
async fn customer(
    ctx: &AppContext,
    headers: &HeaderMap,
) -> Result<security::AuthenticatedUser, StandardError> {
    let actor = security::authenticated_user(ctx, headers).await?;
    if actor.role != "customer" {
        return Err(StandardError::Forbidden("customer role required".into()));
    }
    Ok(actor)
}

/// Publishes the event only after the incident transaction has committed.
fn publish_panic_event(
    ctx: &AppContext,
    trip_id: &str,
    incident: &PanicIncidentDto,
    recipients: Vec<String>,
) {
    if let Some(hub) = ctx.shared_store.get::<TripEventHub>() {
        hub.publish_event(
            recipients.into_iter().collect::<HashSet<_>>(),
            "panic.activated",
            trip_id,
            None,
            &serde_json::json!({ "incident": incident }),
        );
    }
}

/// Creates the canonical per-request REST envelope.
fn envelope<T: Serialize>(data: T) -> ApiEnvelope<T> {
    ApiEnvelope {
        data,
        request_id: Uuid::new_v4().to_string(),
    }
}
