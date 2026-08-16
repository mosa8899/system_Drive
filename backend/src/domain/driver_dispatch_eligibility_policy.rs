//! Dispatch eligibility predicates shared by the matching policy and the
//! durable queue projection (contracts.md §8.3, §11). Pure functions over
//! durable rows; the runtime rebuilder keeps the RAM queues in lockstep with
//! these same rules so the durable query and the projection never diverge.

use chrono::{Duration, NaiveDateTime};

use crate::models::_entities::{
    driver_subscription_exemptions, driver_subscriptions, drivers, users,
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
