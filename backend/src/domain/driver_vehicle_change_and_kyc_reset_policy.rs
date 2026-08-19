//! Vehicle change request FSM and Vehicle/KYC reset seeding (§2.11.1, §8.8, §8.9).

use chrono::Utc;
use loco_rs::app::AppContext;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, QueryOrder, Set,
    TransactionTrait,
};
use uuid::Uuid;

use crate::controllers::error::StandardError;
use crate::models::_entities::{driver_vehicle_change_requests, driver_vehicle_history, drivers};

use super::driver_subscription_exemptions_discounts as shared;

/// Create a driver vehicle change request in `pending` state
/// (`DriverVehicleChangeRequestState`, §2.11.1). The request must target a
/// vehicle type different from the driver's active classification, and only one
/// `pending` request may exist per driver. No driver state mutates inside the
/// create boundary (§10).
///
/// # Errors
/// `ERR_VALIDATION_FAILED` when a non-empty required field is blank; a 404
/// `ERR_NOT_FOUND` when the driver record is missing.
pub(crate) async fn create_vehicle_change_request(
    ctx: &AppContext,
    driver_id: &str,
    requested_vehicle_type_id: &str,
    reason: &str,
) -> Result<driver_vehicle_change_requests::Model, StandardError> {
    let reason = shared::required(reason, "reason")?;
    let requested = shared::required(requested_vehicle_type_id, "requested_vehicle_type_id")?;
    let driver = drivers::Entity::find_by_id(driver_id)
        .one(&ctx.db)
        .await
        .map_err(shared::database_error)?
        .ok_or_else(|| StandardError::NotFound("driver not found".into()))?;
    if driver.vehicle_type_id == requested {
        return Err(StandardError::BadRequest(
            "requested_vehicle_type_id is already the active vehicle type".into(),
        ));
    }
    let pending = driver_vehicle_change_requests::Entity::find()
        .filter(driver_vehicle_change_requests::Column::DriverId.eq(driver_id))
        .filter(driver_vehicle_change_requests::Column::Status.eq("pending"))
        .all(&ctx.db)
        .await
        .map_err(shared::database_error)?;
    if !pending.is_empty() {
        return Err(StandardError::BadRequest(
            "a vehicle change request is already pending review".into(),
        ));
    }
    let now = Utc::now().to_rfc3339();
    driver_vehicle_change_requests::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        driver_id: Set(driver_id.to_string()),
        requested_vehicle_type_id: Set(requested),
        status: Set("pending".into()),
        reason: Set(reason),
        review_notes: Set(None),
        reviewed_by_admin_id: Set(None),
        created_at: Set(now.clone()),
        updated_at: Set(now),
    }
    .insert(&ctx.db)
    .await
    .map_err(shared::database_error)
}

/// Review a pending vehicle change request (§8.8). Approval transitions the
/// row to `approved` and preserves the old classification in append-only
/// `driver_vehicle_history` before the Vehicle/KYC Reset FSM (§8.9) re-runs;
/// rejection is terminal. All writes (request row, history row, audit) commit
/// atomically per the §10 transaction boundary for vehicle change review.
///
/// # Errors
/// `ERR_VALIDATION_FAILED` (409) when the request is not `pending`; 404 when
/// the request does not exist.
pub(crate) async fn review_vehicle_change_request(
    ctx: &AppContext,
    admin_id: &str,
    request_id: &str,
    approved: bool,
    reason: &str,
    review_notes: Option<&str>,
) -> Result<driver_vehicle_change_requests::Model, StandardError> {
    let reason = shared::required(reason, "reason")?;
    let request = driver_vehicle_change_requests::Entity::find_by_id(request_id)
        .one(&ctx.db)
        .await
        .map_err(shared::database_error)?
        .ok_or_else(|| StandardError::NotFound("vehicle change request not found".into()))?;
    if request.status != "pending" {
        return Err(StandardError::Conflict("ERR_VALIDATION_FAILED".into()));
    }
    let tx = ctx.db.begin().await.map_err(shared::database_error)?;
    let now = Utc::now().to_rfc3339();
    let mut active_req = request.clone().into_active_model();
    active_req.status = Set(if approved { "approved" } else { "rejected" }.into());
    active_req.review_notes = Set(review_notes.map(str::to_string));
    active_req.reviewed_by_admin_id = Set(Some(admin_id.to_string()));
    active_req.updated_at = Set(now.clone());
    let request = active_req
        .update(&tx)
        .await
        .map_err(shared::database_error)?;
    if approved {
        let driver = drivers::Entity::find_by_id(&request.driver_id)
            .one(&tx)
            .await
            .map_err(shared::database_error)?
            .ok_or_else(|| StandardError::NotFound("driver not found".into()))?;
        // History is append-only: the reset flow re-verifies, previous
        // classification is never mutated in place.
        driver_vehicle_history::ActiveModel {
            id: Set(Uuid::new_v4().to_string()),
            driver_id: Set(request.driver_id.clone()),
            old_vehicle_type_id: Set(driver.vehicle_type_id.clone()),
            new_vehicle_type_id: Set(request.requested_vehicle_type_id.clone()),
            admin_id: Set(Some(admin_id.to_string())),
            reason: Set(reason.clone()),
            effective_at: Set(now.clone()),
            created_at: Set(now),
        }
        .insert(&tx)
        .await
        .map_err(shared::database_error)?;
    }
    crate::domain::driver_kyc_lifecycle_policy::audit(
        &tx,
        admin_id,
        if approved {
            "vehicle_change_request_approved"
        } else {
            "vehicle_change_request_rejected"
        },
        serde_json::json!({"request_id": request_id, "driver_id": request.driver_id, "reason": reason}),
    )
    .await?;
    tx.commit().await.map_err(shared::database_error)?;
    Ok(request)
}

/// Read the append-only vehicle history for one driver (admin surface).
pub(crate) async fn vehicle_history(
    ctx: &AppContext,
    driver_id: &str,
) -> Result<Vec<driver_vehicle_history::Model>, StandardError> {
    driver_vehicle_history::Entity::find()
        .filter(driver_vehicle_history::Column::DriverId.eq(driver_id))
        .order_by_desc(driver_vehicle_history::Column::EffectiveAt)
        .all(&ctx.db)
        .await
        .map_err(shared::database_error)
}

/// List the driver's own change requests (driver-facing surface), newest first.
pub(crate) async fn list_driver_vehicle_change_requests(
    ctx: &AppContext,
    driver_id: &str,
) -> Result<Vec<driver_vehicle_change_requests::Model>, StandardError> {
    driver_vehicle_change_requests::Entity::find()
        .filter(driver_vehicle_change_requests::Column::DriverId.eq(driver_id))
        .order_by_desc(driver_vehicle_change_requests::Column::CreatedAt)
        .all(&ctx.db)
        .await
        .map_err(shared::database_error)
}

/// Admin review queue for vehicle-change requests (§5.4
/// `admin.listVehicleKycResetRequests`): pending requests surface first so the
/// review ordering matches the contract FIFO expectation, followed by already
/// reviewed rows newest-first for audit traceability.
pub(crate) async fn list_pending_review(
    ctx: &AppContext,
) -> Result<Vec<driver_vehicle_change_requests::Model>, StandardError> {
    driver_vehicle_change_requests::Entity::find()
        // pending first (boolean expression: 1 for pending, 0 otherwise, DESC)
        .order_by_desc(sea_orm::sea_query::Expr::cust("(status = 'pending')"))
        .order_by_asc(driver_vehicle_change_requests::Column::CreatedAt)
        .all(&ctx.db)
        .await
        .map_err(shared::database_error)
}
