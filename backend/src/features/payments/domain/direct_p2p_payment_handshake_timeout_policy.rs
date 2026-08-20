//! Server-time timeout policy for Direct P2P payment handshakes.
//!
//! The continuation worker calls this policy after runtime readiness. Each
//! stale row is reloaded inside its own transaction, so a late customer/driver
//! answer cannot be overwritten after it has already committed.

use chrono::{DateTime, Duration, Utc};
use loco_rs::app::AppContext;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, TransactionTrait};

use crate::{
    controllers::error::StandardError,
    domain::{
        direct_p2p_dispute_creation_and_retention_policy as dispute,
        dispatch_matching_and_offer_timeout_policy::DispatchEvent,
        driver_kyc_lifecycle_policy as kyc,
    },
    models::_entities::{drivers, payments, trips},
};

/// Contract default for a payment answer window.
pub(crate) const PAYMENT_HANDSHAKE_TIMEOUT_SECONDS: i64 = 300;

/// Expire stale payment handshakes and return events for post-commit publish.
pub(crate) async fn expire_stale_payment_handshakes(
    ctx: &AppContext,
) -> Result<Vec<DispatchEvent>, StandardError> {
    let now = Utc::now();
    let candidates = payments::Entity::find()
        .filter(payments::Column::PaymentState.is_in([
            "not_started",
            "pending_customer",
            "pending_driver_confirmation",
        ]))
        .all(&ctx.db)
        .await
        .map_err(database_error)?;
    let mut events = Vec::new();

    for candidate in candidates {
        if !is_stale(&candidate.updated_at, now) {
            continue;
        }
        let tx = ctx.db.begin().await.map_err(database_error)?;
        let Some(payment) = payments::Entity::find_by_id(&candidate.id)
            .one(&tx)
            .await
            .map_err(database_error)?
        else {
            tx.rollback().await.map_err(database_error)?;
            continue;
        };
        if !matches!(
            payment.payment_state.as_str(),
            "not_started" | "pending_customer" | "pending_driver_confirmation"
        ) || !is_stale(&payment.updated_at, now)
        {
            tx.rollback().await.map_err(database_error)?;
            continue;
        }
        let trip = trips::Entity::find_by_id(&payment.trip_id)
            .one(&tx)
            .await
            .map_err(database_error)?
            .ok_or_else(|| StandardError::NotFound("trip not found".into()))?;
        let driver_user_id = assigned_driver_user_id(&tx, &trip).await?;
        let (updated_payment, dispute_ticket) = dispute::open_dispute(
            &tx,
            &trip,
            &payment,
            &trip.customer_id,
            "payment_handshake_timeout",
            &now.to_rfc3339(),
        )
        .await?;
        kyc::audit(
            &tx,
            &trip.customer_id,
            "direct_p2p_payment_timed_out",
            serde_json::json!({
                "trip_id": trip.id,
                "payment_id": updated_payment.id,
                "previous_state": payment.payment_state,
                "dispute_ticket_id": dispute_ticket.id,
            }),
        )
        .await?;
        tx.commit().await.map_err(database_error)?;
        let recipients = driver_user_id
            .map(|driver| vec![trip.customer_id.clone(), driver])
            .unwrap_or_else(|| vec![trip.customer_id.clone()]);
        events.push(DispatchEvent {
            recipients,
            event_type: "payment.disputed",
            trip_id: trip.id,
            driver_id: trip.driver_id,
            payload: serde_json::json!({
                "trip_id": updated_payment.trip_id,
                "dispute_ticket_id": dispute_ticket.id,
                "payment_state": updated_payment.payment_state,
                "opened_at": now.to_rfc3339(),
            }),
        });
    }
    Ok(events)
}

/// Compare a durable server timestamp with the timeout cutoff.
fn is_stale(updated_at: &str, now: DateTime<Utc>) -> bool {
    DateTime::parse_from_rfc3339(updated_at)
        .map(|updated| now.signed_duration_since(updated.with_timezone(&Utc)))
        .is_ok_and(|age| age >= Duration::seconds(PAYMENT_HANDSHAKE_TIMEOUT_SECONDS))
}

/// Resolve a driver's user identity for authorized timeout event delivery.
async fn assigned_driver_user_id(
    tx: &sea_orm::DatabaseTransaction,
    trip: &trips::Model,
) -> Result<Option<String>, StandardError> {
    let Some(driver_id) = trip.driver_id.as_deref() else {
        return Ok(None);
    };
    drivers::Entity::find_by_id(driver_id)
        .one(tx)
        .await
        .map_err(database_error)
        .map(|driver| driver.map(|driver| driver.user_id))
}

fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("payment timeout database failure: {error}"))
}
