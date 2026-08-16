//! Customer trip creation endpoint (contracts.md §5.2 `customer.tripCreate`).
//! Authenticates a customer, snapshots the trip price, and returns the live
//! `TripDTO` (possibly already cancelled as `no_driver_available`).

use axum::{extract::State, http::HeaderMap, response::IntoResponse, Json};
use loco_rs::app::AppContext;
use serde::Serialize;
use uuid::Uuid;

use crate::{
    controllers::{
        auth::authentication_security_and_password_recovery as security, error::StandardError,
    },
    domain::trip_creation_and_price_snapshot_policy::{
        create_trip, TripCreateRequest, TripDto,
    },
    ws::publish_dispatch_event,
};

#[derive(Debug, Serialize)]
struct ApiEnvelope<T> {
    data: T,
    request_id: String,
}

fn envelope<T: Serialize>(data: T) -> ApiEnvelope<T> {
    ApiEnvelope {
        data,
        request_id: Uuid::new_v4().to_string(),
    }
}

pub(crate) async fn create(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(request): Json<TripCreateRequest>,
) -> Result<impl IntoResponse, StandardError> {
    let actor = security::authenticated_user(&ctx, &headers).await?;
    if actor.role != "customer" {
        return Err(StandardError::Forbidden("customer role required".into()));
    }
    let outcome = create_trip(&ctx, &actor, request).await?;
    if let Some(event) = &outcome.event {
        publish_dispatch_event(&ctx, event);
    }
    Ok(Json(envelope::<TripDto>(outcome.trip)))
}
