//! Dispatch matching and offer lifecycle (contracts.md §8.1–§8.3, §11).
//!
//! `attempt_dispatch` scans pickup-cell rings (0..=max_dispatch_ring) durably,
//! offering the most senior eligible driver a single 30-second `pending` offer.
//! Accept pins the trip to the driver (FSM matching → driver_assigned); decline
//! and timeout demote the driver to the back of the queue (fresh
//! `queue_joined_at` marker) and continue matching; when no ring has an
//! eligible driver the trip is cancelled as `no_driver_available` and the
//! cancellation is broadcast to the customer.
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
        driver_dispatch_eligibility_policy::{parse_server_time, subscription_is_eligible},
        driver_kyc_lifecycle_policy as kyc,
    },
    models::_entities::{
        dispatch_offers, driver_queue_markers, driver_subscription_exemptions,
        driver_subscriptions, drivers, system_settings, trips, users,
    },
};

pub(crate) const MAX_DISPATCH_RING: u32 = 3;
pub(crate) const DISPATCH_OFFER_TIMEOUT_SECONDS: i64 = 30;
const DEFAULT_HEARTBEAT_RECOVERY_GRACE_SECONDS: i64 = 60;
/// A `matching` trip older than this whose offer never existed (or whose
/// dispatch pass failed) is recovered by the continuation worker sweep.
const STALE_MATCHING_GRACE_SECONDS: i64 = 10;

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

/// Result of accepting an offer: the updated trip plus the events to broadcast.
#[derive(Debug, Clone)]
pub(crate) struct AcceptedDispatchOutcome {
    pub trip: trips::Model,
    #[allow(dead_code)] // `offer` is asserted by DB-backed tests.
    pub offer: dispatch_offers::Model,
    pub events: Vec<DispatchEvent>,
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
            if driver_eligible(&tx, &driver, now_naive, grace).await? {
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
                    (now + Duration::seconds(DISPATCH_OFFER_TIMEOUT_SECONDS)).to_rfc3339(),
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

/// Accept a pending offer on behalf of the authenticated driver. Replays
/// idempotently (same driver + already-assigned trip) and returns
/// `ERR_DISPATCH_CONFLICT` for any other terminal mismatch.
pub(crate) async fn accept_dispatch_offer(
    ctx: &AppContext,
    driver: &drivers::Model,
    offer_id: &str,
) -> Result<AcceptedDispatchOutcome, StandardError> {
    let offer = dispatch_offers::Entity::find_by_id(offer_id)
        .one(&ctx.db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("dispatch offer not found".into()))?;
    if offer.driver_id != driver.id {
        return Err(StandardError::Conflict("ERR_DISPATCH_CONFLICT".into()));
    }
    let trip = trips::Entity::find_by_id(&offer.trip_id)
        .one(&ctx.db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("trip not found".into()))?;
    if offer.status == "accepted" && trip.driver_id.as_deref() == Some(driver.id.as_str()) {
        return Ok(AcceptedDispatchOutcome {
            trip,
            offer,
            events: Vec::new(),
        });
    }
    if offer.status != "pending" || trip.trip_state != "matching" {
        return Err(StandardError::Conflict("ERR_DISPATCH_CONFLICT".into()));
    }

    let tx = ctx.db.begin().await.map_err(database_error)?;
    let now = Utc::now();
    let now_rfc = now.to_rfc3339();

    let mut accepted = offer.clone().into_active_model();
    accepted.status = Set("accepted".into());
    accepted.accepted_at = Set(Some(now_rfc.clone()));
    let accepted_offer = accepted.update(&tx).await.map_err(database_error)?;

    let mut assigned_trip = trip.clone().into_active_model();
    assigned_trip.trip_state = Set("driver_assigned".into());
    assigned_trip.driver_id = Set(Some(driver.id.clone()));
    assigned_trip.assigned_at = Set(Some(now_rfc.clone()));
    assigned_trip.dispatch_ring = Set(offer.ring);
    let assigned_trip = assigned_trip.update(&tx).await.map_err(database_error)?;

    let mut busy_driver = driver.clone().into_active_model();
    busy_driver.driver_state = Set("assigned".into());
    busy_driver.last_assigned_at = Set(Some(now_rfc.clone()));
    busy_driver.updated_at = Set(now_rfc.clone());
    busy_driver.update(&tx).await.map_err(database_error)?;

    driver_queue_markers::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        driver_id: Set(driver.id.clone()),
        old_queue_key: Set(None),
        new_queue_key: Set(offer.queue_key.clone()),
        active_h3_cell_8: Set(driver.active_h3_cell_8.clone().unwrap_or_default()),
        queue_joined_at: Set(
            driver
                .queue_joined_at
                .clone()
                .unwrap_or_else(|| now_rfc.clone()),
        ),
        last_cell_changed_at: Set(now_rfc.clone()),
        reason: Set("assigned".into()),
        source: Set("dispatch_accept".into()),
        created_at: Set(now_rfc.clone()),
    }
    .insert(&tx)
    .await
    .map_err(database_error)?;

    kyc::audit(
        &tx,
        &driver.user_id,
        "dispatch_offer_accepted",
        serde_json::json!({
            "trip_id": trip.id,
            "offer_id": offer.id,
            "driver_id": driver.id,
        }),
    )
    .await?;
    tx.commit().await.map_err(database_error)?;

    let customer_recipient = trip.customer_id.clone();
    let driver_recipient = driver.user_id.clone();
    let events = vec![
        DispatchEvent {
            recipients: vec![customer_recipient.clone(), driver_recipient.clone()],
            event_type: "dispatch.trip_assigned",
            trip_id: trip.id.clone(),
            driver_id: Some(driver.id.clone()),
            payload: serde_json::json!({
                "trip_id": trip.id,
                "offer_id": offer.id,
                "driver_id": driver.id,
            }),
        },
        DispatchEvent {
            recipients: vec![customer_recipient, driver_recipient],
            event_type: "trip.status_changed",
            trip_id: trip.id.clone(),
            driver_id: Some(driver.id.clone()),
            payload: serde_json::json!({
                "trip_id": trip.id,
                "trip_state": "driver_assigned",
                "changed_at": now_rfc,
            }),
        },
    ];
    Ok(AcceptedDispatchOutcome {
        trip: assigned_trip,
        offer: accepted_offer,
        events,
    })
}

/// Decline a pending offer. Demotes the driver to the back of the queue and
/// leaves the trip in `matching` for the caller to continue (`attempt_dispatch`).
/// Returns the affected trip id.
pub(crate) async fn decline_dispatch_offer(
    ctx: &AppContext,
    driver: &drivers::Model,
    offer_id: &str,
) -> Result<String, StandardError> {
    let offer = dispatch_offers::Entity::find_by_id(offer_id)
        .one(&ctx.db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("dispatch offer not found".into()))?;
    if offer.driver_id != driver.id {
        return Err(StandardError::Conflict("ERR_DISPATCH_CONFLICT".into()));
    }
    if offer.status != "pending" {
        return Err(StandardError::Conflict("ERR_DISPATCH_CONFLICT".into()));
    }

    let tx = ctx.db.begin().await.map_err(database_error)?;
    let now = Utc::now();
    let now_rfc = now.to_rfc3339();

    let mut declined = offer.clone().into_active_model();
    declined.status = Set("declined".into());
    declined.declined_at = Set(Some(now_rfc.clone()));
    declined.update(&tx).await.map_err(database_error)?;

    let mut idle_driver = driver.clone().into_active_model();
    idle_driver.driver_state = Set("online_idle".into());
    idle_driver.queue_joined_at = Set(Some(now_rfc.clone()));
    idle_driver.updated_at = Set(now_rfc.clone());
    idle_driver.update(&tx).await.map_err(database_error)?;

    driver_queue_markers::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        driver_id: Set(driver.id.clone()),
        old_queue_key: Set(Some(offer.queue_key.clone())),
        new_queue_key: Set(offer.queue_key.clone()),
        active_h3_cell_8: Set(driver.active_h3_cell_8.clone().unwrap_or_default()),
        queue_joined_at: Set(now_rfc.clone()),
        last_cell_changed_at: Set(now_rfc.clone()),
        reason: Set("driver_decline".into()),
        source: Set("dispatch_decline".into()),
        created_at: Set(now_rfc.clone()),
    }
    .insert(&tx)
    .await
    .map_err(database_error)?;

    kyc::audit(
        &tx,
        &driver.user_id,
        "dispatch_offer_declined",
        serde_json::json!({
            "trip_id": offer.trip_id,
            "offer_id": offer.id,
            "driver_id": driver.id,
        }),
    )
    .await?;
    tx.commit().await.map_err(database_error)?;
    Ok(offer.trip_id)
}

/// Mark every elapsed `pending` offer as `expired` (restoring the driver to
/// `online_idle` at the back of the queue) and continue matching each affected
/// trip. Returns the outcomes to be broadcast by the continuation worker.
pub(crate) async fn timeout_expired_offers(
    ctx: &AppContext,
) -> Result<Vec<DispatchAttemptOutcome>, StandardError> {
    let now = Utc::now();
    let now_naive = now.naive_utc();
    let now_rfc = now.to_rfc3339();
    let expired = dispatch_offers::Entity::find()
        .filter(dispatch_offers::Column::Status.eq("pending"))
        .all(&ctx.db)
        .await
        .map_err(database_error)?
        .into_iter()
        .filter(|offer| {
            parse_server_time(&offer.expires_at).is_some_and(|expires| expires <= now_naive)
        })
        .collect::<Vec<_>>();
    if expired.is_empty() {
        return Ok(Vec::new());
    }

    let tx = ctx.db.begin().await.map_err(database_error)?;
    let mut affected_trips: Vec<String> = Vec::new();
    for offer in &expired {
        let mut stale = offer.clone().into_active_model();
        stale.status = Set("expired".into());
        stale.timeout_at = Set(Some(now_rfc.clone()));
        stale.update(&tx).await.map_err(database_error)?;

        if let Some(driver) = drivers::Entity::find_by_id(&offer.driver_id)
            .one(&tx)
            .await
            .map_err(database_error)?
        {
            if driver.driver_state == "dispatch_pending" {
                let mut idle_driver = driver.clone().into_active_model();
                idle_driver.driver_state = Set("online_idle".into());
                idle_driver.queue_joined_at = Set(Some(now_rfc.clone()));
                idle_driver.updated_at = Set(now_rfc.clone());
                idle_driver.update(&tx).await.map_err(database_error)?;
                driver_queue_markers::ActiveModel {
                    id: Set(Uuid::new_v4().to_string()),
                    driver_id: Set(driver.id.clone()),
                    old_queue_key: Set(Some(offer.queue_key.clone())),
                    new_queue_key: Set(offer.queue_key.clone()),
                    active_h3_cell_8: Set(
                        driver.active_h3_cell_8.clone().unwrap_or_default(),
                    ),
                    queue_joined_at: Set(now_rfc.clone()),
                    last_cell_changed_at: Set(now_rfc.clone()),
                    reason: Set("driver_timeout".into()),
                    source: Set("dispatch_timeout".into()),
                    created_at: Set(now_rfc.clone()),
                }
                .insert(&tx)
                .await
                .map_err(database_error)?;
            }
        }
        affected_trips.push(offer.trip_id.clone());
    }
    tx.commit().await.map_err(database_error)?;

    let mut outcomes = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for trip_id in affected_trips {
        if seen.insert(trip_id.clone()) {
            match attempt_dispatch(ctx, &trip_id).await? {
                DispatchAttemptOutcome::Noop => {}
                outcome => outcomes.push(outcome),
            }
        }
    }
    Ok(outcomes)
}

/// Recover `matching` trips whose dispatch pass failed and left them with no
/// offer (e.g. a database error after the trip insert or after a decline).
/// Only trips older than `STALE_MATCHING_GRACE_SECONDS` are considered so a
/// creation still in flight is not raced; `attempt_dispatch` is a no-op for
/// trips that already hold a pending offer. Called every worker tick.
pub(crate) async fn recover_stale_matching_trips(
    ctx: &AppContext,
) -> Result<Vec<DispatchAttemptOutcome>, StandardError> {
    let cutoff = (Utc::now() - Duration::seconds(STALE_MATCHING_GRACE_SECONDS)).to_rfc3339();
    let candidates = trips::Entity::find()
        .filter(trips::Column::TripState.eq("matching"))
        .filter(trips::Column::CreatedAt.lte(cutoff))
        .all(&ctx.db)
        .await
        .map_err(database_error)?;
    let mut outcomes = Vec::new();
    for trip in candidates {
        let pending = dispatch_offers::Entity::find()
            .filter(dispatch_offers::Column::TripId.eq(&trip.id))
            .filter(dispatch_offers::Column::Status.eq("pending"))
            .one(&ctx.db)
            .await
            .map_err(database_error)?
            .is_some();
        if pending {
            continue;
        }
        match attempt_dispatch(ctx, &trip.id).await? {
            DispatchAttemptOutcome::Noop => {}
            outcome => outcomes.push(outcome),
        }
    }
    Ok(outcomes)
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

async fn driver_eligible(
    tx: &sea_orm::DatabaseTransaction,
    driver: &drivers::Model,
    now: chrono::NaiveDateTime,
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
    let eligible = subscription_is_eligible(driver, &subscriptions, &exemptions, now);
    let heartbeat_fresh = driver
        .heartbeat_at
        .as_deref()
        .and_then(parse_server_time)
        .is_some_and(|heartbeat| {
            heartbeat >= now - Duration::seconds(heartbeat_grace_seconds)
        });
    Ok(user.is_some_and(|user| user.status == "active")
        && eligible
        && heartbeat_fresh
        && driver.active_h3_cell_8.is_some())
}

async fn heartbeat_recovery_grace_seconds(
    tx: &sea_orm::DatabaseTransaction,
) -> Result<i64, StandardError> {
    let setting = system_settings::Entity::find()
        .filter(system_settings::Column::Key.eq("heartbeat_recovery_grace_seconds"))
        .one(tx)
        .await
        .map_err(database_error)?;
    Ok(setting
        .and_then(|row| serde_json::from_str::<i64>(&row.value_json).ok())
        .filter(|value| *value >= 0)
        .unwrap_or(DEFAULT_HEARTBEAT_RECOVERY_GRACE_SECONDS))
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
