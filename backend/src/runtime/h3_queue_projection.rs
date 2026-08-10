use std::cmp::Ordering;

use chrono::{Duration, NaiveDateTime};

use crate::models::_entities::{
    driver_queue_markers, driver_subscription_exemptions, driver_subscriptions, drivers, users,
};

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct QueueKey(String);

impl QueueKey {
    pub(crate) fn from_driver(driver: &drivers::Model) -> Option<Self> {
        driver.active_h3_cell_8.as_ref().map(|cell| {
            Self(format!(
                "{cell}:{}:{}",
                driver.gender, driver.vehicle_type_id
            ))
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct QueueDriverProjection {
    pub(crate) driver_id: String,
    pub(crate) queue_joined_at: NaiveDateTime,
    pub(crate) last_assigned_at: Option<NaiveDateTime>,
}

impl Ord for QueueDriverProjection {
    fn cmp(&self, other: &Self) -> Ordering {
        self.queue_joined_at
            .cmp(&other.queue_joined_at)
            .then_with(|| self.last_assigned_at.cmp(&other.last_assigned_at))
            .then_with(|| self.driver_id.cmp(&other.driver_id))
    }
}

impl PartialOrd for QueueDriverProjection {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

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

pub(crate) fn queue_projection(
    driver: &drivers::Model,
    markers: &[driver_queue_markers::Model],
) -> Option<(QueueKey, QueueDriverProjection)> {
    let key = QueueKey::from_driver(driver)?;
    let marker = markers
        .iter()
        .filter(|marker| marker.driver_id == driver.id && marker.new_queue_key == key.0)
        .max_by_key(|marker| &marker.created_at);
    let queue_joined_at = marker
        .map(|candidate| candidate.queue_joined_at.as_str())
        .or(driver.queue_joined_at.as_deref())
        .and_then(parse_server_time)?;

    Some((
        key,
        QueueDriverProjection {
            driver_id: driver.id.clone(),
            queue_joined_at,
            last_assigned_at: driver
                .last_assigned_at
                .as_deref()
                .and_then(parse_server_time),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::QueueDriverProjection;
    use chrono::NaiveDateTime;

    #[test]
    fn queue_order_preserves_seniority_then_assignment_then_driver_id() {
        let joined = NaiveDateTime::parse_from_str("2026-01-01 09:00:00", "%Y-%m-%d %H:%M:%S")
            .expect("fixed timestamp parses");
        let later = NaiveDateTime::parse_from_str("2026-01-01 10:00:00", "%Y-%m-%d %H:%M:%S")
            .expect("fixed timestamp parses");
        let mut drivers = vec![
            QueueDriverProjection {
                driver_id: "driver-b".into(),
                queue_joined_at: joined,
                last_assigned_at: None,
            },
            QueueDriverProjection {
                driver_id: "driver-a".into(),
                queue_joined_at: joined,
                last_assigned_at: None,
            },
            QueueDriverProjection {
                driver_id: "driver-c".into(),
                queue_joined_at: later,
                last_assigned_at: None,
            },
        ];
        drivers.sort();
        assert_eq!(drivers[0].driver_id, "driver-a");
        assert_eq!(drivers[2].driver_id, "driver-c");
    }
}
