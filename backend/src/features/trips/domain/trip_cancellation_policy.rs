//! Customer/driver trip cancellation (contracts.md §8.1, §8.3, §8.4, §11).
//!
//! Cancellation is allowed from `matching`, `driver_assigned`, and `arrived`
//! only; an `in_progress` trip is governed by settlement and dispute handling
//! (`ERR_TRIP_INVALID_STATE`). Replays against an already-cancelled trip are
//! idempotent. The queue re-entry policy applies: a customer-caused cancel
//! keeps the assigned/pending driver's original `queue_joined_at`; a
//! driver-caused cancel stamps a fresh one so the driver returns to the back.

use chrono::Utc;
use loco_rs::app::AppContext;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, Set, TransactionTrait,
};
use uuid::Uuid;

use crate::{
    controllers::error::StandardError,
    domain::{
        dispatch_matching_and_offer_timeout_policy::DispatchEvent,
        driver_kyc_lifecycle_policy as kyc,
        trip_conversation_membership_and_lifecycle::freeze_trip_conversation,
    },
    models::_entities::{dispatch_offers, driver_queue_markers, drivers, trips},
};

pub(crate) struct TripCancelOutcome {
    pub trip: trips::Model,
    pub events: Vec<DispatchEvent>,
}

/// Cancel an active trip on behalf of an authenticated participant. `role` is
/// `customer` or `driver`; only the trip's own customer and its assigned
/// driver may cancel. Returns the final trip row and the broadcast events.
pub(crate) async fn cancel_trip(
    ctx: &AppContext,
    actor_user_id: &str,
    role: &str,
    trip_id: &str,
    reason_code: Option<&str>,
) -> Result<TripCancelOutcome, StandardError> {
    // Keep the state read and cancellation write in one transaction and
    // serialize concurrent mutations on SQLite's single-writer deployment.
    // Without this, concurrent customer/driver retries can both observe an
    // active trip and race on the first write, or publish duplicate
    // `trip.cancelled` events.
    let _write_guard = crate::runtime::SQLITE_WRITE_LOCK.lock().await;
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let trip = trips::Entity::find_by_id(trip_id)
        .one(&tx)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("trip not found".into()))?;
    let driver = match &trip.driver_id {
        Some(driver_id) => drivers::Entity::find_by_id(driver_id)
            .one(&tx)
            .await
            .map_err(database_error)?,
        None => None,
    };
    let cancelled_by_customer = role == "customer" && trip.customer_id == actor_user_id;
    let cancelled_by_driver = role == "driver"
        && driver
            .as_ref()
            .is_some_and(|driver| driver.user_id == actor_user_id);
    if !cancelled_by_customer && !cancelled_by_driver {
        // Ownership is checked before the idempotent replay so non-participants
        // never observe (or replay) a trip they are not part of.
        return Err(StandardError::ForbiddenCode(
            "ERR_CONVERSATION_FORBIDDEN".into(),
        ));
    }
    if trip.trip_state == "cancelled" {
        tx.rollback().await.map_err(database_error)?;
        return Ok(TripCancelOutcome {
            trip,
            events: Vec::new(),
        });
    }
    if !matches!(
        trip.trip_state.as_str(),
        "matching" | "driver_assigned" | "arrived"
    ) {
        return Err(StandardError::Conflict("ERR_TRIP_INVALID_STATE".into()));
    }

    let now = Utc::now();
    let now_rfc = now.to_rfc3339();
    let default_reason = if cancelled_by_customer {
        "customer_cancel"
    } else {
        "driver_cancel"
    };
    let reason = reason_code
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(default_reason);

    let mut active_trip = trip.clone().into_active_model();
    active_trip.trip_state = Set("cancelled".into());
    active_trip.cancelled_at = Set(Some(now_rfc.clone()));
    active_trip.cancel_reason_code = Set(Some(reason.to_string()));
    active_trip.cancelled_by_user_id = Set(Some(actor_user_id.to_string()));
    let cancelled_trip = active_trip.update(&tx).await.map_err(database_error)?;

    // Expire any pending dispatch offer created for this trip; the offered
    // driver leaves `dispatch_pending` with a fresh seniority stamp.
    let mut offer_driver: Option<drivers::Model> = None;
    if let Some(offer) = dispatch_offers::Entity::find()
        .filter(dispatch_offers::Column::TripId.eq(trip_id))
        .filter(dispatch_offers::Column::Status.eq("pending"))
        .one(&tx)
        .await
        .map_err(database_error)?
    {
        if let Some(offered) = drivers::Entity::find_by_id(&offer.driver_id)
            .one(&tx)
            .await
            .map_err(database_error)?
        {
            if offered.driver_state == "dispatch_pending" {
                let mut idle = offered.clone().into_active_model();
                idle.driver_state = Set("online_idle".into());
                idle.queue_joined_at = Set(Some(now_rfc.clone()));
                idle.updated_at = Set(now_rfc.clone());
                offer_driver = Some(idle.update(&tx).await.map_err(database_error)?);
                let queue_key = offered
                    .active_h3_cell_8
                    .as_ref()
                    .map(|cell| format!("{cell}:{}:{}", offered.gender, offered.vehicle_type_id));
                driver_queue_markers::ActiveModel {
                    id: Set(Uuid::new_v4().to_string()),
                    driver_id: Set(offered.id.clone()),
                    old_queue_key: Set(queue_key.clone()),
                    new_queue_key: Set(queue_key.unwrap_or_else(|| "none".into())),
                    active_h3_cell_8: Set(offered.active_h3_cell_8.clone().unwrap_or_default()),
                    queue_joined_at: Set(now_rfc.clone()),
                    last_cell_changed_at: Set(now_rfc.clone()),
                    reason: Set("trip_cancelled_offer_expired".to_string()),
                    source: Set("trip_cancel".into()),
                    created_at: Set(now_rfc.clone()),
                }
                .insert(&tx)
                .await
                .map_err(database_error)?;
            }
        }
        let mut expired = offer.into_active_model();
        expired.status = Set("expired".into());
        expired.timeout_at = Set(Some(now_rfc.clone()));
        expired.update(&tx).await.map_err(database_error)?;
    }

    let driver_recipient = driver.as_ref().map(|driver| driver.user_id.clone());
    if let Some(driver) = driver {
        if matches!(
            driver.driver_state.as_str(),
            "dispatch_pending" | "assigned"
        ) {
            let mut idle = driver.clone().into_active_model();
            idle.driver_state = Set("online_idle".into());
            if cancelled_by_driver {
                // Driver-caused cancel: fresh seniority (back of the queue).
                idle.queue_joined_at = Set(Some(now_rfc.clone()));
            }
            idle.updated_at = Set(now_rfc.clone());
            idle.update(&tx).await.map_err(database_error)?;
            let queue_key = driver
                .active_h3_cell_8
                .as_ref()
                .map(|cell| format!("{cell}:{}:{}", driver.gender, driver.vehicle_type_id));
            driver_queue_markers::ActiveModel {
                id: Set(Uuid::new_v4().to_string()),
                driver_id: Set(driver.id.clone()),
                old_queue_key: Set(queue_key.clone()),
                new_queue_key: Set(queue_key.unwrap_or_else(|| "none".into())),
                active_h3_cell_8: Set(driver.active_h3_cell_8.clone().unwrap_or_default()),
                queue_joined_at: Set(if cancelled_by_driver {
                    now_rfc.clone()
                } else {
                    driver
                        .queue_joined_at
                        .clone()
                        .unwrap_or_else(|| now_rfc.clone())
                }),
                last_cell_changed_at: Set(now_rfc.clone()),
                reason: Set(if cancelled_by_driver {
                    "trip_cancelled_driver_caused".to_string()
                } else {
                    "trip_cancelled_customer_caused".to_string()
                }),
                source: Set("trip_cancel".into()),
                created_at: Set(now_rfc.clone()),
            }
            .insert(&tx)
            .await
            .map_err(database_error)?;
        }
    }

    freeze_trip_conversation(&tx, &cancelled_trip).await?;
    kyc::audit(
        &tx,
        actor_user_id,
        "trip_cancelled",
        serde_json::json!({"trip_id": trip_id, "reason": reason, "role": role}),
    )
    .await?;
    tx.commit().await.map_err(database_error)?;

    let mut recipients = vec![trip.customer_id.clone()];
    if let Some(driver_user) = driver_recipient {
        recipients.push(driver_user);
    } else if let Some(offered) = &offer_driver {
        recipients.push(offered.user_id.clone());
    }
    let event = DispatchEvent {
        recipients,
        event_type: "trip.cancelled",
        trip_id: trip.id.clone(),
        driver_id: trip.driver_id.clone(),
        payload: serde_json::json!({
            "trip_id": trip.id,
            "cancel_reason_code": reason,
            "cancelled_at": now_rfc,
            "cancelled_by_user_id": actor_user_id,
        }),
    };
    Ok(TripCancelOutcome {
        trip: cancelled_trip,
        events: vec![event],
    })
}

fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("trip cancellation database failure: {error}"))
}
