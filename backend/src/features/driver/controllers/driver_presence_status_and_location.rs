//! Driver presence + location surface (contracts.md §5.3): `driver.getStatus`,
//! `driver.updateStatus`, `driver.publishLocation`, `driver.publishBatchLocation`.
//! Status transitions follow the §8.3 FSM; location samples are durable
//! (§9.4 `location_snapshots`) with H3 queue movement debounce and trip-scoped
//! live broadcasts (§6.3). The WS session reuses the same domain entry points.

use axum::{extract::State, http::HeaderMap, response::IntoResponse, Json};
use loco_rs::app::AppContext;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    controllers::error::StandardError,
    domain::{
        driver_kyc_lifecycle_policy as kyc,
        driver_location_and_h3_cell_movement_policy::{
            self as location, DriverH3CellMovementTracker, LocationOutcome, LocationSample,
        },
        driver_presence_status_and_heartbeat_policy as presence,
    },
    models::_entities::drivers,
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

#[derive(Debug, Deserialize)]
pub(crate) struct StatusUpdateBody {
    status: String,
    #[serde(default)]
    break_kind: Option<String>,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SingleLocationBody {
    #[serde(flatten)]
    sample: LocationSample,
}

#[derive(Debug, Deserialize)]
pub(crate) struct BatchLocationBody {
    samples: Vec<LocationSample>,
    #[serde(default)]
    trip_id: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    client_request_id: Option<String>,
}

/// Shared cell-movement tracker for REST sessions. The WebSocket sessions use
/// the process-wide tracker from `AppContext::shared_store` so debounce state
/// is unified across transports.
fn rest_tracker(ctx: &AppContext) -> Option<DriverH3CellMovementTracker> {
    ctx.shared_store.get::<DriverH3CellMovementTracker>()
}

/// `GET /api/v1/driver/status` — `DriverStatusDTO` (§4.1).
pub async fn status(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    let (_actor, driver, _user) = kyc::current_driver(&ctx, &headers).await?;
    let status = presence::status_for_driver(&ctx, &driver).await?;
    Ok(Json(envelope(status)))
}

/// `PATCH /api/v1/driver/status` — §8.3 transitions. `break_kind` is required
/// for `status = on_break` and ignored otherwise (§4.2).
pub(crate) async fn update_status(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<StatusUpdateBody>,
) -> Result<impl IntoResponse, StandardError> {
    let (_actor, driver, _user) = kyc::current_driver(&ctx, &headers).await?;
    let updated = presence::update_status(
        &ctx,
        driver,
        body.status.as_str(),
        body.break_kind.as_deref(),
        body.note.as_deref(),
    )
    .await?;
    let status = presence::status_for_driver(&ctx, &updated).await?;
    Ok(Json(envelope(status)))
}

/// `POST /api/v1/driver/location` — one durable snapshot + queue movement +
/// authorized live broadcast (returns `ApiSuccessEnvelopeDTO`).
pub(crate) async fn publish_location(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<SingleLocationBody>,
) -> Result<impl IntoResponse, StandardError> {
    let (_actor, driver, _user) = kyc::current_driver(&ctx, &headers).await?;
    ingest(&ctx, &driver, body.sample, "rest").await?;
    Ok(Json(envelope(serde_json::json!({}))))
}

/// `POST /api/v1/driver/location/batch` — reconnect compensation (§11): an
/// ordered list of buffered samples; an absent per-sample `trip_id` falls
/// back to the request-level `trip_id`.
pub(crate) async fn publish_batch_location(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<BatchLocationBody>,
) -> Result<impl IntoResponse, StandardError> {
    let (_actor, mut driver, _user) = kyc::current_driver(&ctx, &headers).await?;
    for mut sample in body.samples {
        if sample.trip_id.is_none() {
            sample.trip_id = body.trip_id.clone();
        }
        let (updated, _) = ingest(&ctx, &driver, sample.clone(), "batch").await?;
        driver = updated;
    }
    Ok(Json(envelope(serde_json::json!({}))))
}

/// Shared ingest path used by REST and the WebSocket `driver.location` event.
/// Returns the post-move driver row so callers can chain samples.
pub(crate) async fn ingest(
    ctx: &AppContext,
    driver: &drivers::Model,
    sample: LocationSample,
    source: &str,
) -> Result<(drivers::Model, LocationOutcome), StandardError> {
    let tracker = rest_tracker(ctx)
        .ok_or_else(|| StandardError::InternalServerError("location tracker unavailable".into()))?;
    let (updated, outcome) =
        location::process_location_sample(ctx, &tracker, driver.clone(), sample, source).await?;
    if let Some(event) = &outcome.driver_location_event {
        publish_dispatch_event(ctx, event);
    }
    if let Some(event) = &outcome.trip_eta_event {
        publish_dispatch_event(ctx, event);
    }
    Ok((updated, outcome))
}

/// Called by the WebSocket session for an incoming `driver.location` event.
pub(crate) async fn ingest_from_websocket(
    ctx: &AppContext,
    driver: &drivers::Model,
    sample: LocationSample,
) -> Result<(), StandardError> {
    ingest(ctx, driver, sample, "websocket").await.map(|_| ())
}

/// Called by the WebSocket session for `driver.heartbeat`.
pub(crate) async fn heartbeat_from_websocket(
    ctx: &AppContext,
    user_id: &str,
) -> Result<(), StandardError> {
    presence::record_heartbeat(ctx, user_id).await
}

/// Called by the WebSocket session for `driver.status`.
pub(crate) async fn status_from_websocket(
    ctx: &AppContext,
    driver: drivers::Model,
    status: &str,
    break_kind: Option<&str>,
) -> Result<(), StandardError> {
    presence::update_status(ctx, driver, status, break_kind, None)
        .await
        .map(|_| ())
}
