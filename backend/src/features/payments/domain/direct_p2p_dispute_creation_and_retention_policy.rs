//! Direct P2P dispute creation and conversation-retention policy.
//!
//! A denial creates at most one dispute ticket and changes the payment and
//! conversation states in the same transaction as the triggering answer.

use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseTransaction, EntityTrait, IntoActiveModel, QueryFilter,
    Set,
};
use uuid::Uuid;

use crate::{
    controllers::error::StandardError,
    models::_entities::{dispute_tickets, financial_audit, payments, trip_conversations, trips},
};

/// Open one dispute ticket and make the payment terminal in the same tx.
pub(crate) async fn open_dispute(
    tx: &DatabaseTransaction,
    trip: &trips::Model,
    payment: &payments::Model,
    opened_by_user_id: &str,
    reason: &str,
    now: &str,
) -> Result<(payments::Model, dispute_tickets::Model), StandardError> {
    open_dispute_with_state(
        tx,
        trip,
        payment,
        opened_by_user_id,
        reason,
        now,
        "disputed",
    )
    .await
}

/// Open a conflict dispute without overwriting the original answer evidence.
pub(crate) async fn open_conflict_dispute(
    tx: &DatabaseTransaction,
    trip: &trips::Model,
    payment: &payments::Model,
    opened_by_user_id: &str,
    reason: &str,
    now: &str,
) -> Result<(payments::Model, dispute_tickets::Model), StandardError> {
    open_dispute_with_state(
        tx,
        trip,
        payment,
        opened_by_user_id,
        reason,
        now,
        "conflict_disputed",
    )
    .await
}

/// Persist one dispute ticket and the selected terminal handshake state.
async fn open_dispute_with_state(
    tx: &DatabaseTransaction,
    trip: &trips::Model,
    payment: &payments::Model,
    opened_by_user_id: &str,
    reason: &str,
    now: &str,
    payment_state: &str,
) -> Result<(payments::Model, dispute_tickets::Model), StandardError> {
    let dispute = if let Some(existing) = dispute_tickets::Entity::find()
        .filter(dispute_tickets::Column::PaymentId.eq(&payment.id))
        .one(tx)
        .await
        .map_err(database_error)?
    {
        existing
    } else {
        dispute_tickets::ActiveModel {
            id: Set(Uuid::new_v4().to_string()),
            trip_id: Set(trip.id.clone()),
            payment_id: Set(Some(payment.id.clone())),
            status: Set("open".into()),
            opened_by_user_id: Set(opened_by_user_id.into()),
            assigned_admin_id: Set(None),
            resolution_code: Set(None),
            resolution_notes: Set(None),
            created_at: Set(now.into()),
            closed_at: Set(None),
        }
        .insert(tx)
        .await
        .map_err(database_error)?
    };

    let mut active = payment.clone().into_active_model();
    active.payment_state = Set(payment_state.into());
    active.dispute_ticket_id = Set(Some(dispute.id.clone()));
    active.updated_at = Set(now.into());
    let payment = active.update(tx).await.map_err(database_error)?;

    if let Some(conversation) = trip_conversations::Entity::find()
        .filter(trip_conversations::Column::TripId.eq(&trip.id))
        .one(tx)
        .await
        .map_err(database_error)?
    {
        if conversation.state == "frozen" {
            let mut active = conversation.into_active_model();
            active.state = Set("retained_for_dispute".into());
            active.updated_at = Set(now.into());
            active.update(tx).await.map_err(database_error)?;
        }
    }

    financial_audit(
        tx,
        trip,
        &payment,
        "payment_dispute_opened",
        Some(opened_by_user_id),
        serde_json::json!({"reason": reason, "dispute_ticket_id": dispute.id}),
        now,
    )
    .await?;
    Ok((payment, dispute))
}

/// Append one immutable financial-audit row for a payment decision.
pub(crate) async fn financial_audit(
    tx: &DatabaseTransaction,
    trip: &trips::Model,
    payment: &payments::Model,
    event_type: &str,
    actor_user_id: Option<&str>,
    payload: serde_json::Value,
    created_at: &str,
) -> Result<(), StandardError> {
    financial_audit::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        trip_id: Set(Some(trip.id.clone())),
        payment_id: Set(Some(payment.id.clone())),
        event_type: Set(event_type.into()),
        actor_user_id: Set(actor_user_id.map(str::to_string)),
        payload_json: Set(payload.to_string()),
        created_at: Set(created_at.into()),
    }
    .insert(tx)
    .await
    .map_err(database_error)?;
    Ok(())
}

fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("dispute creation database failure: {error}"))
}
