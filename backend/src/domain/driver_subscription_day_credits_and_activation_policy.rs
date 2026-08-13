//! Subscription day credits: grant policy, active-subscription extension, and
//! pending-credit application rules (§17.3, FSM §8.6, errors §7).
//!
//! All grants are audit-tracked and atomic; credits never touch MyPay because
//! the paid checkout path remains contract-blocked (§14).

use chrono::{DateTime, Duration, Utc};
use loco_rs::app::AppContext;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, QueryOrder, Set,
    TransactionTrait,
};
use uuid::Uuid;

use crate::{
    controllers::error::StandardError,
    domain::driver_kyc_lifecycle_policy as kyc,
    models::_entities::{
        dispute_tickets, driver_subscriptions, drivers, financial_audit, subscription_day_credits,
    },
};

/// Grant day credits to a driver. If the driver holds an `active` or
/// `grace_period` subscription, the credit applies immediately by extending
/// `ends_at` from `max(now, ends_at)` (credits never revive an expired
/// subscription; they only extend a live one). Otherwise the credit stays
/// pending until the first later subscription becomes `active`.
///
/// # Errors
/// `ERR_VALIDATION_FAILED` for bad input; `ERR_DAY_CREDIT_REQUIRES_DISPUTED_TRIP`
/// when `trip_id` has no dispute ticket; `ERR_NOT_FOUND` when the driver or
/// trip does not exist.
pub(crate) async fn grant_day_credits(
    ctx: &AppContext,
    admin_id: &str,
    driver_id: &str,
    trip_id: Option<&str>,
    days_credited: i32,
    reason: &str,
) -> Result<subscription_day_credits::Model, StandardError> {
    let reason = required(reason, "reason")?;
    if days_credited <= 0 {
        return Err(StandardError::BadRequest(
            "days_credited must be a positive integer".into(),
        ));
    }
    drivers::Entity::find_by_id(driver_id)
        .one(&ctx.db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("driver not found".into()))?;
    if let Some(trip_id) = trip_id {
        let dispute_exists = dispute_tickets::Entity::find()
            .filter(dispute_tickets::Column::TripId.eq(trip_id))
            .one(&ctx.db)
            .await
            .map_err(database_error)?
            .is_some();
        if !dispute_exists {
            return Err(StandardError::BadRequestCode(
                "ERR_DAY_CREDIT_REQUIRES_DISPUTED_TRIP".into(),
            ));
        }
    }
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let now = Utc::now();
    let now_rfc = now.to_rfc3339();
    let target = driver_subscriptions::Entity::find()
        .filter(driver_subscriptions::Column::DriverId.eq(driver_id))
        .filter(driver_subscriptions::Column::SubscriptionState.is_in(["active", "grace_period"]))
        .order_by_desc(driver_subscriptions::Column::CreatedAt)
        .one(&tx)
        .await
        .map_err(database_error)?;
    let (applied_at, applied_subscription_id) = match target {
        Some(subscription) => {
            // FIFO (§4.2): drain older pending credits onto the live
            // subscription before applying the new credit, preserving the
            // `created_at` ordering of the extension window.
            drain_pending_day_credits(&tx, driver_id, &subscription.id).await?;
            let refreshed = driver_subscriptions::Entity::find_by_id(&subscription.id)
                .one(&tx)
                .await
                .map_err(database_error)?
                .ok_or_else(|| StandardError::NotFound("subscription not found".into()))?;
            let refreshed_id = refreshed.id.clone();
            let base = refreshed
                .ends_at
                .as_deref()
                .and_then(|end| DateTime::parse_from_rfc3339(end).ok())
                .map(|parsed| parsed.with_timezone(&Utc))
                .filter(|end| *end > now)
                .unwrap_or(now);
            let extended = base + Duration::days(days_credited as i64);
            let mut active = refreshed.into_active_model();
            active.ends_at = Set(Some(extended.to_rfc3339()));
            active.updated_at = Set(now_rfc.clone());
            active.update(&tx).await.map_err(database_error)?;
            (Some(now_rfc.clone()), Some(refreshed_id))
        }
        None => (None, None),
    };
    let credit = subscription_day_credits::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        driver_id: Set(driver_id.to_string()),
        trip_id: Set(trip_id.map(str::to_string)),
        days_credited: Set(days_credited),
        reason: Set(reason.clone()),
        admin_id: Set(admin_id.to_string()),
        applied_at: Set(applied_at),
        applied_subscription_id: Set(applied_subscription_id),
        created_at: Set(now_rfc.clone()),
    }
    .insert(&tx)
    .await
    .map_err(database_error)?;
    financial_audit::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        trip_id: Set(trip_id.map(str::to_string)),
        payment_id: Set(None),
        event_type: Set("subscription_day_credit_granted".into()),
        actor_user_id: Set(Some(admin_id.to_string())),
        payload_json: Set(
            serde_json::json!({
                "driver_id": driver_id,
                "days_credited": days_credited,
                "reason": reason,
                "applied_subscription_id": credit.applied_subscription_id
            })
            .to_string(),
        ),
        created_at: Set(now_rfc),
    }
    .insert(&tx)
    .await
    .map_err(database_error)?;
    kyc::audit(
        &tx,
        admin_id,
        "subscription_day_credit_granted",
        serde_json::json!({"driver_id": driver_id, "days": days_credited, "reason": reason}),
    )
    .await?;
    tx.commit().await.map_err(database_error)?;
    Ok(credit)
}

/// Apply all pending FIFO day credits (oldest `created_at` first) to the given
/// subscription, extending `ends_at` from `max(now, ends_at)` and marking each
/// credit applied in the caller-owned transaction. No-op when nothing is
/// pending. Shared by `grant_day_credits` (which drains before applying a new
/// credit) and by the future MyPay activation path.
async fn drain_pending_day_credits(
    tx: &sea_orm::DatabaseTransaction,
    driver_id: &str,
    subscription_id: &str,
) -> Result<(), StandardError> {
    let pending = subscription_day_credits::Entity::find()
        .filter(subscription_day_credits::Column::DriverId.eq(driver_id))
        .filter(subscription_day_credits::Column::AppliedAt.is_null())
        .order_by_asc(subscription_day_credits::Column::CreatedAt)
        .all(tx)
        .await
        .map_err(database_error)?;
    if pending.is_empty() {
        return Ok(());
    }
    let subscription = driver_subscriptions::Entity::find_by_id(subscription_id)
        .one(tx)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("subscription not found".into()))?;
    let now = Utc::now();
    let total_days: i64 = pending.iter().map(|credit| credit.days_credited as i64).sum();
    let base = subscription
        .ends_at
        .as_deref()
        .and_then(|end| DateTime::parse_from_rfc3339(end).ok())
        .map(|parsed| parsed.with_timezone(&Utc))
        .filter(|end| *end > now)
        .unwrap_or(now);
    let now_rfc = now.to_rfc3339();
    let mut active = subscription.into_active_model();
    active.ends_at = Set(Some((base + Duration::days(total_days)).to_rfc3339()));
    active.updated_at = Set(now_rfc.clone());
    active.update(tx).await.map_err(database_error)?;
    for credit in pending {
        let mut active_credit = credit.into_active_model();
        active_credit.applied_at = Set(Some(now_rfc.clone()));
        active_credit.applied_subscription_id = Set(Some(subscription_id.to_string()));
        active_credit.update(tx).await.map_err(database_error)?;
    }
    Ok(())
}

/// Transactional entry point for the future MyPay activation path; drains all
/// pending credits onto the subscription that just became `active`.
#[allow(dead_code)]
pub(crate) async fn apply_pending_day_credits(
    ctx: &AppContext,
    driver_id: &str,
    subscription_id: &str,
) -> Result<(), StandardError> {
    let tx = ctx.db.begin().await.map_err(database_error)?;
    drain_pending_day_credits(&tx, driver_id, subscription_id).await?;
    tx.commit().await.map_err(database_error)
}

fn required(value: &str, field: &str) -> Result<String, StandardError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(StandardError::BadRequest(format!("{field} is required")));
    }
    Ok(value.to_string())
}

pub(crate) fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("subscription credits DB failure: {error}"))
}
