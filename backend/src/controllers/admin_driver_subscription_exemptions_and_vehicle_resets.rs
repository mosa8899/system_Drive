//! Admin HTTP surfaces for subscription exemptions (512), discount grants
//! (1024), and driver vehicle/kyc reset review (2048).
//!
//! Every mutating handler validates the admin permission bitmask, delegates
//! state changes to the domain policy, and relies on `StandardError` for wire
//! codes. List endpoints return the shared success envelope; empty results
//! serialize as `[]` rather than 404. Wire DTOs live in the sibling
//! `admin_subscription_ops_dto` module.

use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    Json,
};
use loco_rs::app::AppContext;
use std::collections::HashMap;

use crate::{
    controllers::{
        admin_subscription_ops_dto::{
            envelope, DiscountDto, DiscountExpireRequest, DiscountGrantRequest, Envelope,
            ExemptionDto, ExemptionGrantRequest, ExemptionRevokeRequest, VehicleChangeRequestDto,
            VehicleHistoryDto, VehicleResetReviewRequest,
        },
        error::StandardError,
    },
    domain::{
        driver_subscription_exemptions_discounts as money,
        driver_vehicle_change_and_kyc_reset_policy as vehicle_change,
    },
};

/// `GET /api/v1/admin/driver-exemptions` — `admin.listDriverExemptions`.
pub async fn list_exemptions(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Envelope<Vec<ExemptionDto>>>, StandardError> {
    money::require_admin(&ctx, &headers, money::MANAGE_EXEMPTIONS).await?;
    let items = money::list_exemptions(&ctx, params.get("driver_id").map(String::as_str))
        .await?
        .into_iter()
        .map(ExemptionDto::from)
        .collect();
    Ok(Json(envelope(items)))
}

/// `POST /api/v1/admin/driver-exemptions` — `admin.grantDriverExemption`.
pub async fn grant_exemption(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<ExemptionGrantRequest>,
) -> Result<Json<Envelope<ExemptionDto>>, StandardError> {
    let admin_id = money::require_admin(&ctx, &headers, money::MANAGE_EXEMPTIONS).await?;
    let exemption = money::grant_exemption(
        &ctx,
        &admin_id,
        &body.driver_id,
        &body.reason,
        &body.starts_at,
        body.expires_at.as_deref(),
    )
    .await?;
    Ok(Json(envelope(ExemptionDto::from(exemption))))
}

/// `POST /api/v1/admin/driver-exemptions/{exemption_id}/revoke`.
pub async fn revoke_exemption(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(exemption_id): Path<String>,
    Json(body): Json<ExemptionRevokeRequest>,
) -> Result<Json<Envelope<ExemptionDto>>, StandardError> {
    let admin_id = money::require_admin(&ctx, &headers, money::MANAGE_EXEMPTIONS).await?;
    let exemption =
        money::revoke_exemption(&ctx, &admin_id, &exemption_id, &body.reason).await?;
    Ok(Json(envelope(ExemptionDto::from(exemption))))
}

/// `GET /api/v1/admin/subscription-discounts` — `admin.listSubscriptionDiscounts`.
pub async fn list_discounts(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Envelope<Vec<DiscountDto>>>, StandardError> {
    money::require_admin(&ctx, &headers, money::MANAGE_SUBSCRIPTION_DISCOUNTS).await?;
    let items = money::list_discounts(&ctx, params.get("driver_id").map(String::as_str))
        .await?
        .into_iter()
        .map(DiscountDto::from)
        .collect();
    Ok(Json(envelope(items)))
}

/// `POST /api/v1/admin/subscription-discounts` — `admin.grantSubscriptionDiscount`.
pub async fn grant_discount(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<DiscountGrantRequest>,
) -> Result<Json<Envelope<DiscountDto>>, StandardError> {
    let admin_id =
        money::require_admin(&ctx, &headers, money::MANAGE_SUBSCRIPTION_DISCOUNTS).await?;
    let grant = money::grant_discount(
        &ctx,
        &admin_id,
        money::DiscountGrantInput {
            driver_id: body.driver_id.as_deref(),
            gender: body.gender.as_deref(),
            vehicle_type_id: body.vehicle_type_id.as_deref(),
            plan_id: body.plan_id.as_deref(),
            discount_type: &body.discount_type,
            discount_value: &body.discount_value,
            reason: &body.reason,
            starts_at: &body.starts_at,
            expires_at: body.expires_at.as_deref(),
        },
    )
    .await?;
    Ok(Json(envelope(DiscountDto::from(grant))))
}

/// `POST /api/v1/admin/subscription-discounts/{discount_id}/expire`.
pub async fn expire_discount(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(discount_id): Path<String>,
    Json(body): Json<DiscountExpireRequest>,
) -> Result<Json<Envelope<DiscountDto>>, StandardError> {
    let admin_id =
        money::require_admin(&ctx, &headers, money::MANAGE_SUBSCRIPTION_DISCOUNTS).await?;
    let grant = money::expire_discount(&ctx, &admin_id, &discount_id, &body.reason).await?;
    Ok(Json(envelope(DiscountDto::from(grant))))
}

/// `GET /api/v1/admin/vehicle-kyc-reset-requests` — `admin.listVehicleKycResetRequests`.
pub async fn list_reset_requests(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<Json<Envelope<Vec<VehicleChangeRequestDto>>>, StandardError> {
    money::require_admin(&ctx, &headers, money::MANAGE_DRIVER_VEHICLE_CHANGES).await?;
    let items = vehicle_change::list_pending_review(&ctx)
        .await?
        .into_iter()
        .map(VehicleChangeRequestDto::from)
        .collect();
    Ok(Json(envelope(items)))
}

/// `POST /api/v1/admin/vehicle-kyc-reset-requests/{request_id}/review` —
/// `admin.reviewVehicleKycResetRequest`. The route operates on
/// `driver_vehicle_change_requests.id` per the contract; the
/// `AdminVehicleKycResetRequestDTO.status` is restricted to
/// `approved|rejected`.
pub async fn review_reset_request(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(request_id): Path<String>,
    Json(body): Json<VehicleResetReviewRequest>,
) -> Result<Json<Envelope<VehicleChangeRequestDto>>, StandardError> {
    let admin_id =
        money::require_admin(&ctx, &headers, money::MANAGE_DRIVER_VEHICLE_CHANGES).await?;
    if !matches!(body.status.as_str(), "approved" | "rejected") {
        return Err(StandardError::BadRequest(
            "status must be approved or rejected".into(),
        ));
    }
    let request = vehicle_change::review_vehicle_change_request(
        &ctx,
        &admin_id,
        &request_id,
        body.status == "approved",
        &body.reason,
        body.review_notes.as_deref(),
    )
    .await?;
    Ok(Json(envelope(VehicleChangeRequestDto::from(request))))
}

/// `GET /api/v1/admin/driver-vehicle-history/{driver_id}` —
/// `admin.getDriverVehicleHistory`. Append-only history rows are returned
/// newest-first; no record is ever mutated in place.
pub async fn driver_vehicle_history(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(driver_id): Path<String>,
) -> Result<Json<Envelope<Vec<VehicleHistoryDto>>>, StandardError> {
    money::require_admin(&ctx, &headers, money::MANAGE_DRIVER_VEHICLE_CHANGES).await?;
    let items = vehicle_change::vehicle_history(&ctx, &driver_id)
        .await?
        .into_iter()
        .map(VehicleHistoryDto::from)
        .collect();
    Ok(Json(envelope(items)))
}
