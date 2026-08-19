//! Driver location ingest and H3 queue cell movement (contracts.md §8.3, §8.11,
//! §11). Samples are durable `location_snapshots` stamped with server time
//! (device `recorded_at` is never authoritative). When an `online_idle` driver
//! stabilizes in a different cell — debounce + consecutive-sample hysteresis —
//! the driver moves queues: the old queue key is left, the new one is entered
//! with a fresh `queue_joined_at`, and the move is recorded in
//! `driver_queue_markers` (§11: seniority never crosses cells).
//!
//! During an active trip the sample produces an authorized `driver.location`
//! broadcast to the customer plus a server-computed `trip.eta` event.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::{Duration, Utc};
use h3o::{LatLng, Resolution};
use loco_rs::app::AppContext;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, Set, TransactionTrait,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    controllers::error::StandardError,
    domain::{
        dispatch_matching_and_offer_timeout_policy::DispatchEvent,
        driver_kyc_lifecycle_policy as kyc,
        vehicle_catalog_pricing_and_estimation::{fallback_geodesic, GeoPoint},
    },
    models::_entities::{drivers, location_snapshots, trips},
};

pub(crate) const H3_CELL_CHANGE_DEBOUNCE_SECONDS: i64 = 45;
pub(crate) const H3_CELL_CHANGE_MIN_CONSECUTIVE_SAMPLES: i32 = 5;

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct LocationSample {
    pub lat: f64,
    pub lng: f64,
    pub accuracy_m: f64,
    pub recorded_at: String,
    #[serde(default)]
    pub trip_id: Option<String>,
    #[serde(default)]
    pub heading_deg: Option<f64>,
    #[serde(default)]
    pub speed_kph: Option<f64>,
    #[serde(default)]
    #[allow(dead_code)]
    pub client_request_id: Option<String>,
}

#[derive(Debug, Default)]
pub(crate) struct LocationOutcome {
    pub driver_location_event: Option<DispatchEvent>,
    pub trip_eta_event: Option<DispatchEvent>,
}

#[derive(Debug, Default, Clone)]
struct CellMoveCandidate {
    cell: String,
    consecutive: i32,
}

/// Process-wide debounce state for cross-cell queue moves. RAM-only by design
/// (§11): after restart the hysteresis restarts, and durable truth wins.
/// `Clone` shares the same underlying map (registered once in shared_store).
#[derive(Clone, Default)]
pub(crate) struct DriverH3CellMovementTracker {
    candidates: Arc<Mutex<HashMap<String, CellMoveCandidate>>>,
}

impl DriverH3CellMovementTracker {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Observe one sample's cell. Returns `true` when the debounce window and
    /// the consecutive-sample count both pass and the move should persist.
    fn cell_move_approved(
        &self,
        driver_id: &str,
        observed_cell: &str,
        last_cell_changed_at: Option<&str>,
        now: chrono::NaiveDateTime,
    ) -> bool {
        let debounce_ok = last_cell_changed_at
            .and_then(|value| {
                crate::domain::driver_dispatch_eligibility_policy::parse_server_time(value)
            })
            .is_none_or(|changed_at| {
                now - changed_at >= Duration::seconds(H3_CELL_CHANGE_DEBOUNCE_SECONDS)
            });
        let mut candidates = match self.candidates.lock() {
            Ok(guard) => guard,
            Err(_) => return false,
        };
        let candidate = candidates.entry(driver_id.to_string()).or_default();
        if candidate.cell == observed_cell {
            candidate.consecutive += 1;
        } else {
            candidate.cell = observed_cell.to_string();
            candidate.consecutive = 1;
        }
        if candidate.consecutive >= H3_CELL_CHANGE_MIN_CONSECUTIVE_SAMPLES && debounce_ok {
            candidates.remove(driver_id);
            true
        } else {
            false
        }
    }

    pub(crate) fn clear(&self, driver_id: &str) {
        if let Ok(mut candidates) = self.candidates.lock() {
            candidates.remove(driver_id);
        }
    }
}

/// Persist one location sample and apply queue-cell movement + authorized
/// live-broadcast rules. `source` is `rest`, `batch`, or `websocket`.
pub(crate) async fn process_location_sample(
    ctx: &AppContext,
    tracker: &DriverH3CellMovementTracker,
    driver: drivers::Model,
    sample: LocationSample,
    source: &str,
) -> Result<(drivers::Model, LocationOutcome), StandardError> {
    if !sample.lat.is_finite()
        || !sample.lng.is_finite()
        || !(-90.0..=90.0).contains(&sample.lat)
        || !(-180.0..=180.0).contains(&sample.lng)
    {
        return Err(StandardError::BadRequest("invalid coordinates".into()));
    }
    if !sample.accuracy_m.is_finite() || sample.accuracy_m < 0.0 {
        return Err(StandardError::BadRequest("invalid accuracy_m".into()));
    }
    if sample.recorded_at.trim().is_empty() {
        return Err(StandardError::BadRequest("recorded_at is required".into()));
    }

    // All timeouts, ordering, and age decisions use server time only (§11).
    let server_recorded_at = Utc::now();
    let recorded_rfc = server_recorded_at.to_rfc3339();
    let observed_cell = LatLng::new(sample.lat, sample.lng)
        .map_err(|_| StandardError::BadRequest("invalid coordinates".into()))?
        .to_cell(Resolution::Eight)
        .to_string();

    let trip = resolve_sample_trip(ctx, &driver, sample.trip_id.as_deref()).await?;

    let mut persisted_driver = driver.clone();
    if driver.driver_state == "online_idle"
        && driver.active_h3_cell_8.as_deref() != Some(observed_cell.as_str())
        && tracker.cell_move_approved(
            &driver.id,
            &observed_cell,
            driver.last_cell_changed_at.as_deref(),
            server_recorded_at.naive_utc(),
        )
    {
        persisted_driver = move_driver_cell(ctx, &driver, &observed_cell).await?;
    } else if driver.active_h3_cell_8.as_deref() == Some(observed_cell.as_str()) {
        tracker.clear(&driver.id);
    }

    location_snapshots::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        driver_id: Set(driver.id.clone()),
        trip_id: Set(trip.as_ref().map(|trip| trip.id.clone())),
        lat: Set(format!("{:.6}", sample.lat)),
        lng: Set(format!("{:.6}", sample.lng)),
        accuracy_m: Set(Some(format!("{:.1}", sample.accuracy_m))),
        heading_deg: Set(sample.heading_deg.map(|value| format!("{:.1}", value))),
        speed_kph: Set(sample.speed_kph.map(|value| format!("{:.1}", value))),
        recorded_at: Set(recorded_rfc.clone()),
        source: Set(source.to_string()),
        persisted_at: Set(recorded_rfc.clone()),
    }
    .insert(&ctx.db)
    .await
    .map_err(database_error)?;

    let outcome = build_broadcast_events(&persisted_driver, &trip, &sample, &recorded_rfc);
    Ok((persisted_driver, outcome))
}

/// The sample belongs to a trip only when the trip exists, is active, and the
/// driver is the assigned one. Anything else associates no trip (no error).
async fn resolve_sample_trip(
    ctx: &AppContext,
    driver: &drivers::Model,
    trip_id: Option<&str>,
) -> Result<Option<trips::Model>, StandardError> {
    let Some(trip_id) = trip_id else {
        // Fall back to the driver's currently assigned trip when in flight.
        if matches!(driver.driver_state.as_str(), "assigned" | "on_trip") {
            return trips::Entity::find()
                .filter(trips::Column::DriverId.eq(&driver.id))
                .filter(trips::Column::TripState.is_in([
                    "driver_assigned",
                    "arrived",
                    "in_progress",
                ]))
                .one(&ctx.db)
                .await
                .map_err(database_error);
        }
        return Ok(None);
    };
    let trip = trips::Entity::find_by_id(trip_id)
        .one(&ctx.db)
        .await
        .map_err(database_error)?;
    Ok(trip.filter(|trip| {
        trip.driver_id.as_deref() == Some(driver.id.as_str())
            && matches!(
                trip.trip_state.as_str(),
                "driver_assigned" | "arrived" | "in_progress"
            )
    }))
}

/// Queue cell move (§11): old key left, new key entered with fresh seniority,
/// durable marker recorded. Runs inside a single transaction.
async fn move_driver_cell(
    ctx: &AppContext,
    driver: &drivers::Model,
    new_cell: &str,
) -> Result<drivers::Model, StandardError> {
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let now_rfc = Utc::now().to_rfc3339();
    let old_key = driver
        .active_h3_cell_8
        .as_ref()
        .map(|cell| format!("{cell}:{}:{}", driver.gender, driver.vehicle_type_id));
    let new_key = format!("{new_cell}:{}:{}", driver.gender, driver.vehicle_type_id);

    let mut active = driver.clone().into_active_model();
    active.active_h3_cell_8 = Set(Some(new_cell.to_string()));
    active.last_cell_changed_at = Set(Some(now_rfc.clone()));
    // Seniority never crosses cells: the new queue entry stamps fresh.
    active.queue_joined_at = Set(Some(now_rfc.clone()));
    active.updated_at = Set(now_rfc.clone());
    let updated = active.update(&tx).await.map_err(database_error)?;

    crate::models::_entities::driver_queue_markers::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        driver_id: Set(driver.id.clone()),
        old_queue_key: Set(old_key),
        new_queue_key: Set(new_key),
        active_h3_cell_8: Set(new_cell.to_string()),
        queue_joined_at: Set(now_rfc.clone()),
        last_cell_changed_at: Set(now_rfc.clone()),
        reason: Set("cell_change".into()),
        source: Set("location_update".into()),
        created_at: Set(now_rfc),
    }
    .insert(&tx)
    .await
    .map_err(database_error)?;
    kyc::audit(
        &tx,
        &driver.user_id,
        "driver_h3_cell_changed",
        serde_json::json!({"driver_id": driver.id, "new_cell": new_cell}),
    )
    .await?;
    tx.commit().await.map_err(database_error)?;
    Ok(updated)
}

/// Authorized live broadcasts (§6.3): the trip's customer receives the
/// driver's position, and both trip parties receive the server ETA. Nothing
/// broadcasts outside an active trip.
fn build_broadcast_events(
    driver: &drivers::Model,
    trip: &Option<trips::Model>,
    sample: &LocationSample,
    recorded_rfc: &str,
) -> LocationOutcome {
    let Some(trip) = trip else {
        return LocationOutcome::default();
    };
    let location_event = DispatchEvent {
        recipients: vec![trip.customer_id.clone()],
        event_type: "driver.location",
        trip_id: trip.id.clone(),
        driver_id: Some(driver.id.clone()),
        payload: serde_json::json!({
            "trip_id": trip.id,
            "driver_id": driver.id,
            "lat": sample.lat,
            "lng": sample.lng,
            "recorded_at": recorded_rfc,
            "heading_deg": sample.heading_deg,
            "speed_kph": sample.speed_kph,
        }),
    };
    let eta_event = fallback_geodesic(
        &GeoPoint {
            lat: sample.lat,
            lng: sample.lng,
        },
        &GeoPoint {
            lat: trip.dropoff_lat.parse().unwrap_or(0.0),
            lng: trip.dropoff_lng.parse().unwrap_or(0.0),
        },
    )
    .ok()
    .map(|route| DispatchEvent {
        recipients: vec![trip.customer_id.clone(), driver.user_id.clone()],
        event_type: "trip.eta",
        trip_id: trip.id.clone(),
        driver_id: Some(driver.id.clone()),
        payload: serde_json::json!({
            "trip_id": trip.id,
            "eta_seconds": (route.duration_min.to_string().parse::<f64>().unwrap_or(0.0) * 60.0) as i64,
            "distance_km": route.distance_km.to_string(),
            "routing_source": "fallback_geodesic",
            "routing_confidence": "low",
        }),
    });
    LocationOutcome {
        driver_location_event: Some(location_event),
        trip_eta_event: eta_event,
    }
}

fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("driver location database failure: {error}"))
}
