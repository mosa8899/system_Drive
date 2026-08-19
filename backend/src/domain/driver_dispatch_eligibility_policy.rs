//! Dispatch eligibility predicates shared by the matching policy and the
//! durable queue projection (contracts.md §8.3, §11). Pure functions over
//! durable rows; the runtime rebuilder keeps the RAM queues in lockstep with
//! these same rules so the durable query and the projection never diverge.

use chrono::{Duration, NaiveDateTime};
use sea_orm::{
    ColumnTrait, DatabaseConnection, DatabaseTransaction, EntityTrait, QueryFilter, QueryOrder,
};

use crate::{
    controllers::error::StandardError,
    models::_entities::{
        driver_subscription_exemptions, driver_subscriptions, drivers, system_settings, users,
    },
};

/// Parse the server-side DATETIME formats produced by the schema (naive UTC,
/// RFC3339, or `%Y-%m-%d %H:%M:%S%.f`). Returns `None` for malformed values so
/// callers can treat them as absent rather than crash.
pub(crate) fn parse_server_time(value: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M:%S%.f")
        .ok()
        .or_else(|| NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S%.f").ok())
        .or_else(|| {
            chrono::DateTime::parse_from_rfc3339(value)
                .ok()
                .map(|time| time.naive_utc())
        })
}

/// A driver may hold the queue (or accept a ride offer) only when the account
/// is active, the profile is approved, no suspension or break is active, the
/// subscription is eligible, the heartbeat is fresh, and the location is set.
pub(crate) fn is_queue_eligible(
    driver: &drivers::Model,
    user: Option<&users::Model>,
    subscription_eligible: bool,
    now: NaiveDateTime,
    heartbeat_recovery_grace_seconds: i64,
) -> bool {
    let heartbeat_fresh = driver
        .heartbeat_at
        .as_deref()
        .and_then(parse_server_time)
        .is_some_and(|heartbeat| {
            heartbeat >= now - Duration::seconds(heartbeat_recovery_grace_seconds)
        });

    matches!(
        user.map(|candidate| candidate.status.as_str()),
        Some("active")
    ) && driver.driver_state == "online_idle"
        && driver.kyc_state == "approved"
        && !driver.is_suspended
        && driver.break_state == "none"
        && subscription_eligible
        && heartbeat_fresh
        && driver.active_h3_cell_8.is_some()
}

/// True when the driver holds an active subscription (any of the live FSM
/// states) or a currently-active exemption. Drivers are never queue-eligible
/// without one of the two (§8.6).
pub(crate) fn subscription_is_eligible(
    driver: &drivers::Model,
    subscriptions: &[driver_subscriptions::Model],
    exemptions: &[driver_subscription_exemptions::Model],
    now: NaiveDateTime,
) -> bool {
    let exemption_active = exemptions.iter().any(|exemption| {
        exemption.driver_id == driver.id
            && exemption.status == "active"
            && parse_server_time(&exemption.starts_at).is_some_and(|starts_at| starts_at <= now)
            && exemption
                .expires_at
                .as_deref()
                .and_then(parse_server_time)
                .is_none_or(|expires_at| expires_at > now)
    });

    exemption_active
        || subscriptions.iter().any(|subscription| {
            subscription.driver_id == driver.id
                && matches!(
                    subscription.subscription_state.as_str(),
                    "active" | "grace_period" | "exempted" | "overridden"
                )
        })
}

/// Return the current contract-facing subscription state for a driver. A
/// pending payment row is not considered live; an active exemption without a
/// subscription row is surfaced as the derived `exempted` state.
pub(crate) async fn current_subscription_state(
    db: &DatabaseConnection,
    driver: &drivers::Model,
) -> Result<String, StandardError> {
    if let Some(subscription) = driver_subscriptions::Entity::find()
        .filter(driver_subscriptions::Column::DriverId.eq(&driver.id))
        .order_by_desc(driver_subscriptions::Column::CreatedAt)
        .one(db)
        .await
        .map_err(database_error)?
    {
        return Ok(subscription.subscription_state);
    }
    let exemptions = driver_subscription_exemptions::Entity::find()
        .filter(driver_subscription_exemptions::Column::DriverId.eq(&driver.id))
        .all(db)
        .await
        .map_err(database_error)?;
    if subscription_is_eligible(driver, &[], &exemptions, chrono::Utc::now().naive_utc()) {
        return Ok("exempted".into());
    }
    Ok("pending_payment".into())
}

/// Load all durable subscriptions for a driver for an eligibility decision.
pub(crate) async fn subscriptions_for(
    db: &DatabaseConnection,
    driver_id: &str,
) -> Result<Vec<driver_subscriptions::Model>, StandardError> {
    driver_subscriptions::Entity::find()
        .filter(driver_subscriptions::Column::DriverId.eq(driver_id))
        .all(db)
        .await
        .map_err(database_error)
}

/// Load all durable exemptions for a driver for an eligibility decision.
pub(crate) async fn exemptions_for(
    db: &DatabaseConnection,
    driver_id: &str,
) -> Result<Vec<driver_subscription_exemptions::Model>, StandardError> {
    driver_subscription_exemptions::Entity::find()
        .filter(driver_subscription_exemptions::Column::DriverId.eq(driver_id))
        .all(db)
        .await
        .map_err(database_error)
}

/// Evaluate durable driver eligibility inside the dispatch transaction.
pub(crate) async fn driver_is_eligible(
    tx: &DatabaseTransaction,
    driver: &drivers::Model,
    now: NaiveDateTime,
    heartbeat_grace_seconds: i64,
) -> Result<bool, StandardError> {
    let user = users::Entity::find_by_id(&driver.user_id)
        .one(tx)
        .await
        .map_err(database_error)?;
    let subscriptions = driver_subscriptions::Entity::find()
        .filter(driver_subscriptions::Column::DriverId.eq(&driver.id))
        .all(tx)
        .await
        .map_err(database_error)?;
    let exemptions = driver_subscription_exemptions::Entity::find()
        .filter(driver_subscription_exemptions::Column::DriverId.eq(&driver.id))
        .all(tx)
        .await
        .map_err(database_error)?;
    let heartbeat_fresh = driver
        .heartbeat_at
        .as_deref()
        .and_then(parse_server_time)
        .is_some_and(|heartbeat| heartbeat >= now - Duration::seconds(heartbeat_grace_seconds));
    Ok(user.is_some_and(|user| user.status == "active")
        && subscription_is_eligible(driver, &subscriptions, &exemptions, now)
        && heartbeat_fresh
        && driver.active_h3_cell_8.is_some())
}

/// Read the configured heartbeat recovery grace from the current dispatch
/// transaction, defaulting to the contract's one-minute recovery window.
pub(crate) async fn heartbeat_recovery_grace_seconds(
    tx: &DatabaseTransaction,
) -> Result<i64, StandardError> {
    let setting = system_settings::Entity::find()
        .filter(system_settings::Column::Key.eq("heartbeat_recovery_grace_seconds"))
        .one(tx)
        .await
        .map_err(database_error)?;
    Ok(setting
        .and_then(|row| serde_json::from_str::<i64>(&row.value_json).ok())
        .filter(|value| *value >= 0)
        .unwrap_or(60))
}

fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("dispatch eligibility database failure: {error}"))
}
