//! Dispatch offer accept/decline actions (contracts.md §8.1–§8.3, §11).
//!
//! Accept pins the trip to the driver (FSM `matching` → `driver_assigned`,
//! driver presence `dispatch_pending` → `assigned`) and preserves the original
//! `queue_joined_at` through an `assigned` queue marker. Decline demotes the
//! driver to the back of the queue with a fresh `queue_joined_at` and a
//! `driver_decline` marker; the caller continues matching for the trip.

use chrono::Utc;
use loco_rs::app::AppContext;
use sea_orm::{ActiveModelTrait, EntityTrait, IntoActiveModel, Set, TransactionTrait};
use uuid::Uuid;

use crate::{
    controllers::error::StandardError,
    domain::driver_kyc_lifecycle_policy as kyc,
    models::_entities::{dispatch_offers, driver_queue_markers, drivers, trips},
};

/// Result of accepting an offer: the updated trip plus the events to broadcast.
#[derive(Debug, Clone)]
pub(crate) struct AcceptedDispatchOutcome {
    pub trip: trips::Model,
    #[allow(dead_code)] // `offer` is asserted by DB-backed tests.
    pub offer: dispatch_offers::Model,
    pub events: Vec<super::dispatch_matching_and_offer_timeout_policy::DispatchEvent>,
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
        queue_joined_at: Set(driver
            .queue_joined_at
            .clone()
            .unwrap_or_else(|| now_rfc.clone())),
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
        super::dispatch_matching_and_offer_timeout_policy::DispatchEvent {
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
        super::dispatch_matching_and_offer_timeout_policy::DispatchEvent {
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
/// leaves the trip in `matching` for the caller to continue matching.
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

fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("dispatch database failure: {error}"))
}
