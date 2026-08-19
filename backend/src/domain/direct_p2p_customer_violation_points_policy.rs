//! Customer Direct P2P violation-point evidence policy for Phase 13.
//!
//! Points are append-only evidence. A reset is represented by an auth-audit
//! marker, and reaching the configured threshold delegates account suspension
//! to the focused customer-account policy.

use chrono::{DateTime, Utc};
use loco_rs::app::AppContext;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, QueryOrder, Set, TransactionTrait,
};
use uuid::Uuid;

use crate::{
    controllers::error::StandardError,
    domain::{
        direct_p2p_customer_account_suspension_policy as account,
        driver_kyc_lifecycle_policy as kyc,
    },
    models::_entities::{
        auth_audit_log, direct_p2p_violation_points, dispute_tickets, financial_audit,
        system_settings, trips, users,
    },
};

/// List immutable violation evidence for a customer.
pub(crate) async fn list_violations(
    ctx: &AppContext,
    customer_id: &str,
) -> Result<Vec<direct_p2p_violation_points::Model>, StandardError> {
    account::ensure_customer(&ctx.db, customer_id).await?;
    direct_p2p_violation_points::Entity::find()
        .filter(direct_p2p_violation_points::Column::UserId.eq(customer_id))
        .order_by_desc(direct_p2p_violation_points::Column::CreatedAt)
        .all(&ctx.db)
        .await
        .map_err(database_error)
}

/// Append points and suspend the customer when the threshold is met.
pub(crate) async fn increment_violations(
    ctx: &AppContext,
    admin_id: &str,
    customer_id: &str,
    trip_id: Option<&str>,
    points: i32,
    reason_code: &str,
) -> Result<direct_p2p_violation_points::Model, StandardError> {
    if points <= 0 {
        return Err(StandardError::BadRequest(
            "points must be a positive integer".into(),
        ));
    }
    let reason_code = required(reason_code, "reason_code")?;
    account::ensure_customer(&ctx.db, customer_id).await?;
    ensure_disputed_trip(&ctx.db, customer_id, trip_id).await?;
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let now = Utc::now();
    let point = direct_p2p_violation_points::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        user_id: Set(customer_id.to_string()),
        trip_id: Set(trip_id.map(str::to_string)),
        points: Set(points),
        reason_code: Set(reason_code.clone()),
        admin_id: Set(admin_id.to_string()),
        created_at: Set(now.to_rfc3339()),
    }
    .insert(&tx)
    .await
    .map_err(database_error)?;
    let total = points_after_reset(&tx, customer_id).await?;
    let threshold = suspension_threshold(&tx).await?;
    let customer = users::Entity::find_by_id(customer_id)
        .one(&tx)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("customer not found".into()))?;
    let should_suspend = total >= threshold && customer.status == "active";
    if should_suspend {
        account::suspend_inside_transaction(&tx, &customer, admin_id, "violation_threshold", &now)
            .await?;
    }
    kyc::audit(
        &tx,
        admin_id,
        "customer_violation_points_incremented",
        serde_json::json!({
            "customer_id": customer_id,
            "trip_id": trip_id,
            "points": points,
            "total_after_reset": total,
            "threshold": threshold,
            "suspended": should_suspend,
            "reason_code": reason_code,
        }),
    )
    .await?;
    financial_audit(
        &tx,
        trip_id,
        admin_id,
        "customer_violation_points_incremented",
        serde_json::json!({"customer_id": customer_id, "points": points}),
        &now,
    )
    .await?;
    tx.commit().await.map_err(database_error)?;
    Ok(point)
}

/// Verify an optional violation trip belongs to the customer and is disputed.
async fn ensure_disputed_trip(
    db: &sea_orm::DatabaseConnection,
    customer_id: &str,
    trip_id: Option<&str>,
) -> Result<(), StandardError> {
    let Some(trip_id) = trip_id else {
        return Ok(());
    };
    let trip = trips::Entity::find_by_id(trip_id)
        .one(db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("trip not found".into()))?;
    if trip.customer_id != customer_id {
        return Err(StandardError::ForbiddenCode(
            "ERR_CONVERSATION_FORBIDDEN".into(),
        ));
    }
    let has_dispute = dispute_tickets::Entity::find()
        .filter(dispute_tickets::Column::TripId.eq(trip_id))
        .one(db)
        .await
        .map_err(database_error)?
        .is_some();
    if !has_dispute {
        return Err(StandardError::BadRequest(
            "customer violation points require a disputed trip".into(),
        ));
    }
    Ok(())
}

/// Sum evidence created after the latest reset marker.
async fn points_after_reset(
    tx: &sea_orm::DatabaseTransaction,
    customer_id: &str,
) -> Result<i32, StandardError> {
    let reset_at = auth_audit_log::Entity::find()
        .filter(auth_audit_log::Column::UserId.eq(customer_id))
        .filter(auth_audit_log::Column::Action.eq("customer_violation_points_reset"))
        .order_by_desc(auth_audit_log::Column::CreatedAt)
        .one(tx)
        .await
        .map_err(database_error)
        .map(|result| result.map(|row| row.created_at.and_utc()))?;
    let points = direct_p2p_violation_points::Entity::find()
        .filter(direct_p2p_violation_points::Column::UserId.eq(customer_id))
        .all(tx)
        .await
        .map_err(database_error)?;
    Ok(points
        .into_iter()
        .filter(|point| {
            let created = DateTime::parse_from_rfc3339(&point.created_at)
                .map(|value| value.with_timezone(&Utc))
                .ok();
            reset_at
                .as_ref()
                .is_none_or(|reset| created.is_some_and(|created| created > *reset))
        })
        .map(|point| point.points)
        .sum())
}

/// Read the configured suspension threshold, with the contract default of 3.
async fn suspension_threshold(tx: &sea_orm::DatabaseTransaction) -> Result<i32, StandardError> {
    Ok(
        system_settings::Entity::find_by_id("direct_p2p.suspension_threshold")
            .one(tx)
            .await
            .map_err(database_error)?
            .and_then(|setting| serde_json::from_str::<i32>(&setting.value_json).ok())
            .filter(|threshold| *threshold > 0)
            .unwrap_or(3),
    )
}

async fn financial_audit(
    tx: &sea_orm::DatabaseTransaction,
    trip_id: Option<&str>,
    admin_id: &str,
    event_type: &str,
    payload: serde_json::Value,
    now: &DateTime<Utc>,
) -> Result<(), StandardError> {
    financial_audit::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        trip_id: Set(trip_id.map(str::to_string)),
        payment_id: Set(None),
        event_type: Set(event_type.to_string()),
        actor_user_id: Set(Some(admin_id.to_string())),
        payload_json: Set(payload.to_string()),
        created_at: Set(now.to_rfc3339()),
    }
    .insert(tx)
    .await
    .map_err(database_error)?;
    Ok(())
}

fn required(value: &str, field: &str) -> Result<String, StandardError> {
    let value = value.trim();
    if value.is_empty() {
        Err(StandardError::BadRequest(format!("{field} is required")))
    } else {
        Ok(value.to_string())
    }
}

fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("direct P2P violation database failure: {error}"))
}
