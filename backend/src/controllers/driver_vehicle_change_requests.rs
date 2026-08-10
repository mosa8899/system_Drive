//! Driver vehicle change request endpoints (`/api/v1/driver/vehicle-change-requests`).
//!
//! Thin transport layer over `driver_vehicle_change_and_kyc_reset_policy`; the
//! driver-facing surface is restricted to listing the authenticated driver's own
//! requests and creating a new `pending` request (§5.3).

use axum::{extract::State, http::HeaderMap, Json};
use loco_rs::app::AppContext;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    controllers::error::StandardError,
    domain::{
        driver_kyc_lifecycle_policy as identity,
        driver_vehicle_change_and_kyc_reset_policy as policy,
    },
    models::_entities::driver_vehicle_change_requests,
};

/// Canonical success envelope with a fresh `request_id` per response.
#[derive(Serialize)]
pub struct Envelope<T> {
    data: T,
    request_id: String,
}

fn envelope<T>(data: T) -> Envelope<T> {
    Envelope {
        data,
        request_id: Uuid::new_v4().to_string(),
    }
}

/// `DriverVehicleChangeRequestCreateRequestDTO` — contract §4.2.
#[derive(Deserialize)]
pub struct CreateRequest {
    requested_vehicle_type_id: String,
    reason: String,
    #[serde(default)]
    #[allow(dead_code)]
    note: Option<String>,
}

/// `DriverVehicleChangeRequestDTO` — contract §4.1.
#[derive(Serialize)]
pub struct ChangeRequestDto {
    id: String,
    driver_id: String,
    requested_vehicle_type_id: String,
    status: String,
    reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    review_notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reviewed_by_admin_id: Option<String>,
    created_at: String,
    updated_at: String,
}

fn dto(model: driver_vehicle_change_requests::Model) -> ChangeRequestDto {
    ChangeRequestDto {
        id: model.id,
        driver_id: model.driver_id,
        requested_vehicle_type_id: model.requested_vehicle_type_id,
        status: model.status,
        reason: model.reason,
        review_notes: model.review_notes,
        reviewed_by_admin_id: model.reviewed_by_admin_id,
        created_at: model.created_at,
        updated_at: model.updated_at,
    }
}

/// `GET /api/v1/driver/vehicle-change-requests` — `driver.listVehicleChangeRequests`.
pub async fn list(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<Json<Envelope<Vec<ChangeRequestDto>>>, StandardError> {
    let (_, driver, _) = identity::current_driver(&ctx, &headers).await?;
    let items = policy::list_driver_vehicle_change_requests(&ctx, &driver.id)
        .await?
        .into_iter()
        .map(dto)
        .collect();
    Ok(Json(envelope(items)))
}

/// `POST /api/v1/driver/vehicle-change-requests` — `driver.createVehicleChangeRequest`.
pub async fn create(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<CreateRequest>,
) -> Result<Json<Envelope<ChangeRequestDto>>, StandardError> {
    let (_, driver, _) = identity::current_driver(&ctx, &headers).await?;
    let request = policy::create_vehicle_change_request(
        &ctx,
        &driver.id,
        &body.requested_vehicle_type_id,
        &body.reason,
    )
    .await?;
    Ok(Json(envelope(dto(request))))
}
