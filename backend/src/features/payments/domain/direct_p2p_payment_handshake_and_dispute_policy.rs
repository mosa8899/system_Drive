//! Direct P2P payment-handshake transition policy for Phase 13.
//!
//! This module owns the customer/driver answer FSM and post-commit event
//! descriptors. Validation and dispute retention are delegated to focused
//! sibling policies so this file remains transport-independent and auditable.

use chrono::Utc;
use loco_rs::app::AppContext;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, Set, TransactionTrait,
};

use crate::{
    controllers::error::StandardError,
    domain::dispatch_matching_and_offer_timeout_policy::DispatchEvent,
    domain::driver_kyc_lifecycle_policy as kyc,
    domain::{
        direct_p2p_dispute_creation_and_retention_policy as dispute,
        direct_p2p_payment_event_projection_policy as events,
        direct_p2p_payment_handshake_validation_policy as validation,
    },
    models::_entities::{payments, trips},
};

/// Result of a persisted answer. Controllers publish events only after commit.
pub(crate) struct PaymentAnswerOutcome {
    pub(crate) payment: payments::Model,
    pub(crate) events: Vec<DispatchEvent>,
}

/// Persist a customer answer against the pending_customer state.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn answer_customer(
    ctx: &AppContext,
    customer_user_id: &str,
    trip_id: &str,
    answer: &str,
    client_request_id: &str,
    external_ref_id: Option<&str>,
    proof_image_ref: Option<&str>,
    note: Option<&str>,
) -> Result<PaymentAnswerOutcome, StandardError> {
    answer_payment(
        ctx,
        customer_user_id,
        trip_id,
        "customer",
        answer,
        client_request_id,
        external_ref_id,
        proof_image_ref,
        note,
    )
    .await
}

/// Persist a driver answer against the pending_driver_confirmation state.
pub(crate) async fn answer_driver(
    ctx: &AppContext,
    driver_user_id: &str,
    trip_id: &str,
    answer: &str,
    client_request_id: &str,
    note: Option<&str>,
) -> Result<PaymentAnswerOutcome, StandardError> {
    answer_payment(
        ctx,
        driver_user_id,
        trip_id,
        "driver",
        answer,
        client_request_id,
        None,
        None,
        note,
    )
    .await
}

/// Execute one answer path inside a single SQLite transaction.
#[allow(clippy::too_many_arguments)]
async fn answer_payment(
    ctx: &AppContext,
    actor_user_id: &str,
    trip_id: &str,
    actor_role: &str,
    answer: &str,
    client_request_id: &str,
    external_ref_id: Option<&str>,
    proof_image_ref: Option<&str>,
    note: Option<&str>,
) -> Result<PaymentAnswerOutcome, StandardError> {
    let answer = validation::normalized_answer(answer)?;
    let client_request_id = validation::required(client_request_id, "client_request_id")?;
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let trip = trips::Entity::find_by_id(trip_id)
        .one(&tx)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("trip not found".into()))?;
    let driver_user_id = validation::assigned_driver_user_id(&tx, &trip).await?;
    if !validation::is_participant(&trip, &driver_user_id, actor_user_id, actor_role) {
        return Err(StandardError::ForbiddenCode(
            "ERR_CONVERSATION_FORBIDDEN".into(),
        ));
    }
    let payment = payments::Entity::find()
        .filter(payments::Column::TripId.eq(&trip.id))
        .one(&tx)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::Conflict("ERR_PAYMENT_HANDSHAKE_INVALID_STATE".into()))?;

    if let Some(outcome) = replay_if_same_answer(&payment, actor_role, &answer, &client_request_id)
    {
        tx.rollback().await.map_err(database_error)?;
        return Ok(outcome);
    }
    if validation::is_contradictory_answer(&payment, actor_role, &answer)
        && !validation::is_terminal_state(&payment)
    {
        let now = Utc::now().to_rfc3339();
        let (conflict_payment, dispute_ticket) = dispute::open_conflict_dispute(
            &tx,
            &trip,
            &payment,
            actor_user_id,
            "contradictory_duplicate_answer",
            &now,
        )
        .await?;
        kyc::audit(
            &tx,
            actor_user_id,
            "direct_p2p_payment_conflict_disputed",
            serde_json::json!({
                "trip_id": trip.id,
                "payment_id": conflict_payment.id,
                "actor_role": actor_role,
                "answer": answer,
                "client_request_id": client_request_id,
                "dispute_ticket_id": dispute_ticket.id,
            }),
        )
        .await?;
        dispute::financial_audit(
            &tx,
            &trip,
            &conflict_payment,
            "payment_conflict_disputed",
            Some(actor_user_id),
            serde_json::json!({"actor_role": actor_role, "answer": answer}),
            &now,
        )
        .await?;
        tx.commit().await.map_err(database_error)?;
        return Ok(PaymentAnswerOutcome {
            payment: conflict_payment.clone(),
            events: vec![events::disputed(
                &trip,
                [trip.customer_id.clone(), driver_user_id]
                    .into_iter()
                    .collect(),
                &conflict_payment,
                Some(dispute_ticket.id),
                now,
            )],
        });
    }
    validation::reject_wrong_state(&payment, actor_role)?;
    if actor_role == "customer" && answer == "yes" {
        validation::require_transfer_proof(
            &trip.settlement_method,
            external_ref_id,
            proof_image_ref,
        )?;
        if matches!(trip.settlement_method.as_str(), "onepay" | "local_transfer") {
            if let Some(proof_ref) = proof_image_ref {
                validation::verify_transfer_proof_file(&tx, proof_ref, actor_user_id, &trip.id)
                    .await?;
            }
        }
    }

    let now = Utc::now().to_rfc3339();
    let next_state = next_answer_state(actor_role, &answer);
    let mut active = payment.clone().into_active_model();
    if actor_role == "customer" {
        active.customer_answer = Set(Some(answer.clone()));
        active.customer_answer_client_request_id = Set(Some(client_request_id.clone()));
        active.customer_answer_at = Set(Some(now.clone()));
        active.external_ref_id = Set(external_ref_id.map(str::to_string));
        active.proof_image_ref = Set(proof_image_ref.map(str::to_string));
        active.proof_json = Set(validation::proof_json(note));
    } else {
        active.driver_answer = Set(Some(answer.clone()));
        active.driver_answer_client_request_id = Set(Some(client_request_id.clone()));
        active.driver_answer_at = Set(Some(now.clone()));
    }
    active.payment_state = Set(next_state.to_string());
    active.updated_at = Set(now.clone());
    let updated_payment = active.update(&tx).await.map_err(database_error)?;

    kyc::audit(
        &tx,
        actor_user_id,
        "direct_p2p_payment_answered",
        serde_json::json!({
            "trip_id": trip.id,
            "payment_id": updated_payment.id,
            "actor_role": actor_role,
            "answer": answer,
            "payment_state": next_state,
            "client_request_id": client_request_id,
        }),
    )
    .await?;
    dispute::financial_audit(
        &tx,
        &trip,
        &updated_payment,
        "payment_answered",
        Some(actor_user_id),
        serde_json::json!({"actor_role": actor_role, "answer": answer}),
        &now,
    )
    .await?;

    let (final_payment, dispute_id) = if answer == "no" {
        let (payment, dispute_ticket) = dispute::open_dispute(
            &tx,
            &trip,
            &updated_payment,
            actor_user_id,
            &format!("{actor_role}_denied"),
            &now,
        )
        .await?;
        (payment, Some(dispute_ticket.id))
    } else {
        (updated_payment, None)
    };
    tx.commit().await.map_err(database_error)?;

    let event = events::for_answer(&trip, driver_user_id, &final_payment, dispute_id, now);
    Ok(PaymentAnswerOutcome {
        payment: final_payment,
        events: vec![event],
    })
}

/// Return a no-write result when the exact client request is replayed.
fn replay_if_same_answer(
    payment: &payments::Model,
    actor_role: &str,
    answer: &str,
    request_id: &str,
) -> Option<PaymentAnswerOutcome> {
    let (stored_answer, stored_request) = if actor_role == "customer" {
        (
            payment.customer_answer.as_deref(),
            payment.customer_answer_client_request_id.as_deref(),
        )
    } else {
        (
            payment.driver_answer.as_deref(),
            payment.driver_answer_client_request_id.as_deref(),
        )
    };
    (stored_answer == Some(answer) && stored_request == Some(request_id)).then(|| {
        PaymentAnswerOutcome {
            payment: payment.clone(),
            events: Vec::new(),
        }
    })
}

fn next_answer_state(role: &str, answer: &str) -> &'static str {
    match (role, answer) {
        ("customer", "yes") => "pending_driver_confirmation",
        ("driver", "yes") => "confirmed",
        _ => "customer_denied",
    }
}

fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("direct P2P payment database failure: {error}"))
}
