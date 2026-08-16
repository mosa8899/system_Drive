use std::cmp::Ordering;

use chrono::NaiveDateTime;

use crate::{
    domain::driver_dispatch_eligibility_policy::parse_server_time,
    models::_entities::{driver_queue_markers, drivers},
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
        let mut drivers = [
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
