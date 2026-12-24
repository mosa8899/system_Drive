//! Trip lifecycle transitions from `driver_assigned` through `completed`
//! (contracts.md §8.1, §8.4, §8.5, §10). The assigned driver drives all three
//! transitions; each is idempotent (replays return the current trip), persists
//! before any broadcast, and writes audit inside the transaction.
//!
//! `complete` additionally settles the server-side opening of the payment
//! handshake (`not_started` → `pending_customer`, §8.5), freezes the trip
//! conversation (§8.4), and emits both events so the customer can answer.

use chrono::Utc;
use loco_rs::app::AppContext;
use sea_orm::{ActiveModelTrait, EntityTrait, IntoActiveModel, Set, TransactionTrait};
use uuid::Uuid;

use crate::{
    controllers::error::StandardError,
    domain::dispatch_matching_and_offer_timeout_policy::DispatchEvent,
    domain::driver_kyc_lifecycle_policy as kyc,
    domain::trip_conversation_membership_and_lifecycle as conversation,
    models::_entities::driver_queue_markers,
    models::_entities::{drivers, financial_audit, payments, trip_conversations, trips},
};

pub(crate) struct TripLifecycleOutcome {
    pub trip: trips::Model,
    pub events: Vec<DispatchEvent>,
}

enum TargetStage {
    Arrived,
    Started,
    Completed,
}

/// `driver.markTripArrived` — FSM `driver_assigned` → `arrived` (§8.1).
pub(crate) async fn mark_arrived(
    ctx: &AppContext,
    driver_user_id: &str,
    trip_id: &str,
) -> Result<TripLifecycleOutcome, StandardError> {
    transition(ctx, driver_user_id, trip_id, TargetStage::Arrived).await
}

/// `driver.startTrip` — FSM `arrived` → `in_progress` (§8.1).
pub(crate) async fn start_trip(
    ctx: &AppContext,
    driver_user_id: &str,
    trip_id: &str,
) -> Result<TripLifecycleOutcome, StandardError> {
    transition(ctx, driver_user_id, trip_id, TargetStage::Started).await
}

/// `driver.completeTrip` — FSM `in_progress` → `completed` (§8.1) plus the
/// mandatory payment-handshake opening (§8.5) and conversation freeze (§8.4).
pub(crate) async fn complete_trip(
    ctx: &AppContext,
    driver_user_id: &str,
    trip_id: &str,
) -> Result<TripLifecycleOutcome, StandardError> {
    transition(ctx, driver_user_id, trip_id, TargetStage::Completed).await
}

async fn transition(
    ctx: &AppContext,
    driver_user_id: &str,
    trip_id: &str,
    stage: TargetStage,
) -> Result<TripLifecycleOutcome, StandardError> {
    let (from_state, to_state) = match stage {
        TargetStage::Arrived => ("driver_assigned", "arrived"),
        TargetStage::Started => ("arrived", "in_progress"),
        TargetStage::Completed => ("in_progress", "completed"),
    };
    // Read the trip inside the same transaction that performs the transition
    // and serialize concurrent mutations on SQLite's single-writer deployment.
    // This prevents two concurrent stage requests from both observing the
    // previous state, racing on the first write, or emitting duplicate
    // lifecycle events.
    let _write_guard = crate::runtime::SQLITE_WRITE_LOCK.lock().await;
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let trip = trips::Entity::find_by_id(trip_id)
        .one(&tx)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("trip not found".into()))?;
    let assigned_driver = ensure_assigned_driver(&tx, &trip, driver_user_id).await?;
    if trip.trip_state == to_state {
        // Idempotent replay: the transition already persisted.
        tx.rollback().await.map_err(database_error)?;
        return Ok(TripLifecycleOutcome {
            trip,
            events: Vec::new(),
        });
    }
    if trip.trip_state != from_state {
        return Err(StandardError::Conflict("ERR_TRIP_INVALID_STATE".into()));
    }

    let now_rfc = Utc::now().to_rfc3339();

    let mut active_trip = trip.clone().into_active_model();
    active_trip.trip_state = Set(to_state.into());
    match stage {
        TargetStage::Arrived => {}
        TargetStage::Started => active_trip.started_at = Set(Some(now_rfc.clone())),
        TargetStage::Completed => active_trip.completed_at = Set(Some(now_rfc.clone())),
    }
    let updated_trip = active_trip.update(&tx).await.map_err(database_error)?;

    let mut payment_row: Option<payments::Model> = None;
    let mut frozen: Option<trip_conversations::Model> = None;
    if matches!(stage, TargetStage::Completed) {
        payment_row =
            Some(open_payment_handshake(&tx, &updated_trip, &assigned_driver.user_id).await?);
        frozen = conversation::freeze_trip_conversation(&tx, &updated_trip).await?;
    }
    update_driver_presence_after_transition(&tx, &assigned_driver, &stage, &now_rfc).await?;
    let action = match stage {
        TargetStage::Arrived => "trip_driver_arrived",
        TargetStage::Started => "trip_started",
        TargetStage::Completed => "trip_completed",
    };
    kyc::audit(
        &tx,
        driver_user_id,
        action,
        serde_json::json!({"trip_id": updated_trip.id, "at": now_rfc}),
    )
    .await?;
    tx.commit().await.map_err(database_error)?;

    let recipients = vec![updated_trip.customer_id.clone(), driver_user_id.to_string()];
    let mut events = Vec::new();
    if matches!(stage, TargetStage::Arrived) {
        events.push(DispatchEvent {
            recipients: recipients.clone(),
            event_type: "driver.arrived",
            trip_id: updated_trip.id.clone(),
            driver_id: updated_trip.driver_id.clone(),
            payload: serde_json::json!({
                "trip_id": updated_trip.id,
                "arrived_at": now_rfc,
            }),
        });
    }
    events.push(DispatchEvent {
        recipients: recipients.clone(),
        event_type: "trip.status_changed",
        trip_id: updated_trip.id.clone(),
        driver_id: updated_trip.driver_id.clone(),
        payload: serde_json::json!({
            "trip_id": updated_trip.id,
            "trip_state": to_state,
            "changed_at": now_rfc,
        }),
    });
    if let Some(payment) = &payment_row {
        events.push(DispatchEvent {
            recipients: recipients.clone(),
            event_type: "payment.awaiting_customer_answer",
            trip_id: updated_trip.id.clone(),
            driver_id: updated_trip.driver_id.clone(),
            payload: serde_json::json!({
                "trip_id": updated_trip.id,
                "settlement_method": payment.settlement_method,
                "quoted_total_fare": updated_trip.quoted_total_fare,
                "quoted_currency": updated_trip.quoted_currency,
                "opened_at": payment.created_at,
            }),
        });
    }
    if let Some(conversation) = frozen {
        events.push(DispatchEvent {
            recipients,
            event_type: "trip.conversation_frozen",
            trip_id: updated_trip.id.clone(),
            driver_id: updated_trip.driver_id.clone(),
            payload: serde_json::json!({
                "trip_id": updated_trip.id,
                "frozen_at": conversation.frozen_at,
                "retention_until": conversation.retention_until,
            }),
        });
    }
    Ok(TripLifecycleOutcome {
        trip: updated_trip,
        events,
    })
}

/// Only the assigned driver may move the trip forward (§8.1, §10). The trip
/// references `drivers.id`; the bearer identity is compared against the driver
/// row's `user_id`. Non-participants get the participant guard code.
async fn ensure_assigned_driver(
    db: &sea_orm::DatabaseTransaction,
    trip: &trips::Model,
    driver_user_id: &str,
) -> Result<drivers::Model, StandardError> {
    let Some(driver_id) = &trip.driver_id else {
        return Err(StandardError::Conflict("ERR_TRIP_INVALID_STATE".into()));
    };
    let driver = drivers::Entity::find_by_id(driver_id)
        .one(db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::Conflict("ERR_TRIP_INVALID_STATE".into()))?;
    if driver.user_id != driver_user_id {
        return Err(StandardError::ForbiddenCode(
            "ERR_CONVERSATION_FORBIDDEN".into(),
        ));
    }
    Ok(driver)
}

/// Open the handshake `not_started` → `pending_customer` (§8.5) inside the
/// same transaction as the trip completion; commission and platform custody
/// stay zeroed by the payment model invariant (§9.6).
async fn open_payment_handshake(
    tx: &sea_orm::DatabaseTransaction,
    trip: &trips::Model,
    driver_user_id: &str,
) -> Result<payments::Model, StandardError> {
    let now_rfc = Utc::now().to_rfc3339();
    let payment = payments::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        trip_id: Set(trip.id.clone()),
        settlement_method: Set(trip.settlement_method.clone()),
        payment_state: Set("pending_customer".into()),
        customer_answer_client_request_id: Set(None),
        driver_answer_client_request_id: Set(None),
        customer_answer_at: Set(None),
        driver_answer_at: Set(None),
        customer_answer: Set(None),
        driver_answer: Set(None),
        dispute_ticket_id: Set(None),
        proof_image_ref: Set(None),
        external_ref_id: Set(None),
        commission_rate: Set("0".into()),
        platform_collected_amount: Set("0".into()),
        proof_json: Set("{}".into()),
        created_at: Set(now_rfc.clone()),
        updated_at: Set(now_rfc),
    }
    .insert(tx)
    .await
    .map_err(database_error)?;
    financial_audit::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        trip_id: Set(Some(trip.id.clone())),
        payment_id: Set(Some(payment.id.clone())),
        event_type: Set("payment_handshake_opened".into()),
        actor_user_id: Set(Some(driver_user_id.to_string())),
        payload_json: Set(serde_json::json!({
            "trip_id": trip.id,
            "settlement_method": trip.settlement_method,
        })
        .to_string()),
        created_at: Set(Utc::now().to_rfc3339()),
    }
    .insert(tx)
    .await
    .map_err(database_error)?;
    Ok(payment)
}

/// Keep the durable driver presence state synchronized with the trip FSM.
/// Arrival keeps the driver in `assigned`, start moves the driver to
/// `on_trip`, and completion returns the driver to `online_idle` with a fresh
/// queue timestamp so completed-trip re-entry cannot inherit assignment
/// seniority or compete with an active trip.
async fn update_driver_presence_after_transition(
    tx: &sea_orm::DatabaseTransaction,
    driver: &drivers::Model,
    stage: &TargetStage,
    now_rfc: &str,
) -> Result<(), StandardError> {
    let mut active = driver.clone().into_active_model();
    match stage {
        TargetStage::Arrived => return Ok(()),
        TargetStage::Started => {
            active.driver_state = Set("on_trip".into());
        }
        TargetStage::Completed => {
            active.driver_state = Set("online_idle".into());
            active.queue_joined_at = Set(Some(now_rfc.to_string()));
        }
    }
    active.updated_at = Set(now_rfc.to_string());
    active.update(tx).await.map_err(database_error)?;

    if matches!(stage, TargetStage::Completed) {
        let queue_key = driver
            .active_h3_cell_8
            .as_ref()
            .map(|cell| format!("{cell}:{}:{}", driver.gender, driver.vehicle_type_id))
            .unwrap_or_else(|| "none".into());
        driver_queue_markers::ActiveModel {
            id: Set(Uuid::new_v4().to_string()),
            driver_id: Set(driver.id.clone()),
            old_queue_key: Set(Some(queue_key.clone())),
            new_queue_key: Set(queue_key),
            active_h3_cell_8: Set(driver.active_h3_cell_8.clone().unwrap_or_default()),
            queue_joined_at: Set(now_rfc.to_string()),
            last_cell_changed_at: Set(driver
                .last_cell_changed_at
                .clone()
                .unwrap_or_else(|| now_rfc.to_string())),
            reason: Set("trip_completed".into()),
            source: Set("trip_lifecycle".into()),
            created_at: Set(now_rfc.to_string()),
        }
        .insert(tx)
        .await
        .map_err(database_error)?;
    }
    Ok(())
}

fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("trip lifecycle database failure: {error}"))
}
