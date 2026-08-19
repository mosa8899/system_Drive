//! Dispatch matching and offer timeout (contracts.md §8.1–§8.3, §11).
//!
//! `attempt_dispatch` scans pickup-cell rings (0..=max_dispatch_ring) durably,
//! offering the most senior eligible driver a single 30-second `pending` offer.
//! When no ring has an eligible driver the trip is cancelled as
//! `no_driver_available` and the cancellation is broadcast to the customer.
//! `timeout_expired_offers` expires elapsed offers (restoring each driver to
//! `online_idle` at the back of the queue) so matching can continue.
//!
//! Broadcasts are returned as `DispatchEvent` descriptors and emitted by the
//! caller (controller or continuation worker) through the shared event hub.

use std::str::FromStr;

use chrono::{Duration, Utc};
use h3o::CellIndex;
use loco_rs::app::AppContext;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, QueryOrder, Set,
    TransactionTrait,
};
use uuid::Uuid;

use crate::{
    controllers::error::StandardError,
    domain::{
        driver_dispatch_eligibility_policy::{
            driver_is_eligible, heartbeat_recovery_grace_seconds,
        },
        driver_kyc_lifecycle_policy as kyc,
    },
    models::_entities::{dispatch_offers, drivers, trips},
};

pub(crate) const MAX_DISPATCH_RING: u32 = 3;
pub(crate) const DISPATCH_OFFER_TIMEOUT_SECONDS: i64 = 30;
/// A domain-produced real-time event to be published by the caller. `payload`
/// mirrors the matching shared contract DTO (§6.3).
#[derive(Debug, Clone)]
pub(crate) struct DispatchEvent {
    pub recipients: Vec<String>,
    pub event_type: &'static str,
    pub trip_id: String,
    pub driver_id: Option<String>,
    pub payload: serde_json::Value,
}

/// Result of one matching pass. `Noop` keeps idempotency when the trip is not
/// in `matching` or already has a pending offer.
#[derive(Debug, Clone)]
pub(crate) enum DispatchAttemptOutcome {
    #[allow(dead_code)] // `trip` is asserted by DB-backed tests.
    OfferCreated {
        trip: trips::Model,
        event: DispatchEvent,
    },
    Noop,
    #[allow(dead_code)] // `trip` is asserted by DB-backed tests.
    NoDriver {
        trip: trips::Model,
        event: DispatchEvent,
    },
}

/// Run one matching pass for a trip. Safe to call concurrently: the transaction
/// guards on trip state and on any existing pending offer.
pub(crate) async fn attempt_dispatch(
    ctx: &AppContext,
    trip_id: &str,
) -> Result<DispatchAttemptOutcome, StandardError> {
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let trip = trips::Entity::find_by_id(trip_id)
        .one(&tx)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("trip not found".into()))?;
    if trip.trip_state != "matching" {
        tx.rollback().await.map_err(database_error)?;
        return Ok(DispatchAttemptOutcome::Noop);
    }
    let already_offered = dispatch_offers::Entity::find()
        .filter(dispatch_offers::Column::TripId.eq(trip_id))
        .filter(dispatch_offers::Column::Status.eq("pending"))
        .one(&tx)
        .await
        .map_err(database_error)?
        .is_some();
    if already_offered {
        tx.rollback().await.map_err(database_error)?;
        return Ok(DispatchAttemptOutcome::Noop);
    }

    let now = Utc::now();
    let now_naive = now.naive_utc();
    let now_rfc = now.to_rfc3339();
    let grace = heartbeat_recovery_grace_seconds(&tx).await?;
    let pickup_cell = CellIndex::from_str(&trip.pickup_h3_cell_8)
        .map_err(|_| StandardError::BadRequestCode("ERR_INVALID_H3_CELL".into()))?;
    let mut rings = pickup_cell.grid_disk_distances::<Vec<_>>(MAX_DISPATCH_RING);
    rings.sort_by_key(|(_, ring)| *ring);

    let mut candidate: Option<(drivers::Model, i32, String)> = None;
    'scan: for (cell, ring) in rings {
        let key = format!("{cell}:{}:{}", trip.gender, trip.vehicle_type_id);
        let cell_drivers = drivers::Entity::find()
            .filter(drivers::Column::ActiveH3Cell8.eq(cell.to_string()))
            .filter(drivers::Column::Gender.eq(&trip.gender))
            .filter(drivers::Column::VehicleTypeId.eq(&trip.vehicle_type_id))
            .filter(drivers::Column::DriverState.eq("online_idle"))
            .filter(drivers::Column::KycState.eq("approved"))
            .filter(drivers::Column::IsSuspended.eq(false))
            .filter(drivers::Column::BreakState.eq("none"))
            .filter(drivers::Column::QueueJoinedAt.is_not_null())
            .order_by_asc(drivers::Column::QueueJoinedAt)
            .order_by_asc(drivers::Column::LastAssignedAt)
            .order_by_asc(drivers::Column::Id)
            .all(&tx)
            .await
            .map_err(database_error)?;
        for driver in cell_drivers {
            if has_existing_offer(&tx, trip_id, &driver.id).await? {
                continue;
            }
            if driver_is_eligible(&tx, &driver, now_naive, grace).await? {
                candidate = Some((driver, ring as i32, key));
                break 'scan;
            }
        }
    }

    match candidate {
        Some((driver, ring, key)) => {
            let offer = dispatch_offers::ActiveModel {
                id: Set(Uuid::new_v4().to_string()),
                trip_id: Set(trip_id.to_string()),
                driver_id: Set(driver.id.clone()),
                queue_key: Set(key),
                ring: Set(ring),
                status: Set("pending".into()),
                expires_at: Set(
                    (now + Duration::seconds(DISPATCH_OFFER_TIMEOUT_SECONDS)).to_rfc3339()
                ),
                accepted_at: Set(None),
                declined_at: Set(None),
                timeout_at: Set(None),
                created_at: Set(now_rfc.clone()),
            }
            .insert(&tx)
            .await
            .map_err(database_error)?;
            let mut idle_driver = driver.clone().into_active_model();
            idle_driver.driver_state = Set("dispatch_pending".into());
            idle_driver.updated_at = Set(now_rfc.clone());
            idle_driver.update(&tx).await.map_err(database_error)?;
            kyc::audit(
                &tx,
                &trip.customer_id,
                "dispatch_offer_created",
                serde_json::json!({
                    "trip_id": trip_id,
                    "offer_id": offer.id,
                    "driver_id": driver.id,
                    "ring": ring,
                }),
            )
            .await?;
            tx.commit().await.map_err(database_error)?;
            let event = DispatchEvent {
                recipients: vec![driver.user_id.clone()],
                event_type: "dispatch.ride_request",
                trip_id: trip.id.clone(),
                driver_id: Some(driver.id.clone()),
                payload: serde_json::json!({
                    "trip_id": trip.id,
                    "offer_id": offer.id,
                    "queue_key": offer.queue_key,
                    "pickup": {
                        "lat": parse_f64(&trip.pickup_lat),
                        "lng": parse_f64(&trip.pickup_lng),
                        "text": trip.pickup_text,
                    },
                    "dropoff": {
                        "lat": parse_f64(&trip.dropoff_lat),
                        "lng": parse_f64(&trip.dropoff_lng),
                        "text": trip.dropoff_text,
                    },
                    "eta_seconds": (parse_duration_min(&trip.estimated_duration_min) * 60.0) as i64,
                    "distance_km": trip.estimated_distance_km,
                }),
            };
            Ok(DispatchAttemptOutcome::OfferCreated { trip, event })
        }
        None => {
            let mut cancelled = trip.clone().into_active_model();
            cancelled.trip_state = Set("cancelled".into());
            cancelled.cancelled_at = Set(Some(now_rfc.clone()));
            cancelled.cancel_reason_code = Set(Some("no_driver_available".into()));
            cancelled.cancelled_by_user_id = Set(Some(trip.customer_id.clone()));
            cancelled.update(&tx).await.map_err(database_error)?;
            kyc::audit(
                &tx,
                &trip.customer_id,
                "trip_cancelled_no_driver",
                serde_json::json!({"trip_id": trip_id, "reason": "no_driver_available"}),
            )
            .await?;
            tx.commit().await.map_err(database_error)?;
            let event = DispatchEvent {
                recipients: vec![trip.customer_id.clone()],
                event_type: "trip.cancelled",
                trip_id: trip.id.clone(),
                driver_id: None,
                payload: serde_json::json!({
                    "trip_id": trip.id,
                    "cancel_reason_code": "no_driver_available",
                    "cancelled_at": now_rfc,
                    "cancelled_by_user_id": trip.customer_id,
                }),
            };
            Ok(DispatchAttemptOutcome::NoDriver { trip, event })
        }
    }
}

async fn has_existing_offer(
    tx: &sea_orm::DatabaseTransaction,
    trip_id: &str,
    driver_id: &str,
) -> Result<bool, StandardError> {
    let offer = dispatch_offers::Entity::find()
        .filter(dispatch_offers::Column::TripId.eq(trip_id))
        .filter(dispatch_offers::Column::DriverId.eq(driver_id))
        .one(tx)
        .await
        .map_err(database_error)?;
    Ok(offer.is_some())
}

fn parse_f64(value: &str) -> f64 {
    value.parse::<f64>().unwrap_or(0.0)
}

fn parse_duration_min(value: &str) -> f64 {
    value.parse::<f64>().unwrap_or(0.0)
}

fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("dispatch database failure: {error}"))
}
