//! Driver dispatch offer actions (contracts.md §5.3 `driver.acceptDispatchOffer`,
//! `driver.declineDispatchOffer`). Accept pins the trip to the driver and
//! publishes assignment/status events; decline demotes the driver and continues
//! matching to the next candidate (or cancels the trip as `no_driver_available`).

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    response::IntoResponse,
    Json,
};
use loco_rs::app::AppContext;
use serde::Serialize;
use uuid::Uuid;

use crate::{
    controllers::error::StandardError,
    domain::{
        dispatch_matching_and_offer_timeout_policy::{self as dispatch, DispatchAttemptOutcome},
        dispatch_offer_accept_decline_policy as offer_actions, driver_kyc_lifecycle_policy as kyc,
        trip_creation_and_price_snapshot_policy::to_dto,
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

pub async fn accept(
    Path(offer_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    let (_actor, driver, _user) = kyc::current_driver(&ctx, &headers).await?;
    let outcome = offer_actions::accept_dispatch_offer(&ctx, &driver, &offer_id).await?;
    for event in &outcome.events {
        publish_dispatch_event(&ctx, event);
    }
    Ok(Json(envelope(to_dto(&outcome.trip))))
}

pub async fn decline(
    Path(offer_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    let (_actor, driver, _user) = kyc::current_driver(&ctx, &headers).await?;
    let trip_id = offer_actions::decline_dispatch_offer(&ctx, &driver, &offer_id).await?;
    match dispatch::attempt_dispatch(&ctx, &trip_id).await? {
        DispatchAttemptOutcome::OfferCreated { event, .. } => {
            publish_dispatch_event(&ctx, &event);
        }
        DispatchAttemptOutcome::NoDriver { event, .. } => {
            publish_dispatch_event(&ctx, &event);
        }
        DispatchAttemptOutcome::Noop => {}
    }
    Ok(Json(envelope(serde_json::json!({}))))
}
