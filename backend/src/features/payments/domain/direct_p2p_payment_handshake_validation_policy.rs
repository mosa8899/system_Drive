//! Validation and participant helpers for the Direct P2P payment handshake.
//!
//! The answer policy calls these helpers before opening or committing its
//! transaction transition. Keeping validation separate makes the handshake
//! FSM easier to audit and prevents transport concerns from leaking in.

use sea_orm::{DatabaseTransaction, EntityTrait};

use crate::{
    controllers::error::StandardError,
    models::_entities::{drivers, payments, trips},
};

/// Load the assigned driver's user identity for membership checks and events.
pub(crate) async fn assigned_driver_user_id(
    tx: &DatabaseTransaction,
    trip: &trips::Model,
) -> Result<String, StandardError> {
    let driver_id = trip
        .driver_id
        .as_deref()
        .ok_or_else(|| StandardError::Conflict("ERR_PAYMENT_HANDSHAKE_INVALID_STATE".into()))?;
    drivers::Entity::find_by_id(driver_id)
        .one(tx)
        .await
        .map_err(database_error)?
        .map(|driver| driver.user_id)
        .ok_or_else(|| StandardError::Conflict("ERR_PAYMENT_HANDSHAKE_INVALID_STATE".into()))
}

/// Check the actor against the immutable customer/driver trip membership.
pub(crate) fn is_participant(
    trip: &trips::Model,
    driver_user_id: &str,
    actor_user_id: &str,
    actor_role: &str,
) -> bool {
    (actor_role == "customer" && trip.customer_id == actor_user_id)
        || (actor_role == "driver" && driver_user_id == actor_user_id)
}

/// Reject answers that do not match the current handshake phase.
pub(crate) fn reject_wrong_state(
    payment: &payments::Model,
    actor_role: &str,
) -> Result<(), StandardError> {
    let expected = if actor_role == "customer" {
        "pending_customer"
    } else {
        "pending_driver_confirmation"
    };
    if payment.payment_state == expected {
        Ok(())
    } else {
        Err(StandardError::Conflict(
            "ERR_PAYMENT_HANDSHAKE_INVALID_STATE".into(),
        ))
    }
}

/// Detect a second answer that contradicts the actor's durable answer.
pub(crate) fn is_contradictory_answer(
    payment: &payments::Model,
    actor_role: &str,
    answer: &str,
) -> bool {
    let stored_answer = if actor_role == "customer" {
        payment.customer_answer.as_deref()
    } else {
        payment.driver_answer.as_deref()
    };
    stored_answer.is_some_and(|stored| stored != answer)
}

/// Identify terminal handshake states before accepting any duplicate input.
pub(crate) fn is_terminal_state(payment: &payments::Model) -> bool {
    matches!(
        payment.payment_state.as_str(),
        "confirmed" | "disputed" | "conflict_disputed"
    )
}

/// Enforce proof metadata for non-cash direct settlements.
pub(crate) fn require_transfer_proof(
    settlement_method: &str,
    external_ref_id: Option<&str>,
    proof_image_ref: Option<&str>,
) -> Result<(), StandardError> {
    if matches!(settlement_method, "onepay" | "local_transfer")
        && (external_ref_id.is_none_or(|value| value.trim().is_empty())
            || proof_image_ref.is_none_or(|value| value.trim().is_empty()))
    {
        return Err(StandardError::BadRequest(
            "external_ref_id and proof_image_ref are required for transfer settlement".into(),
        ));
    }
    Ok(())
}

/// Verify that a referenced proof file is a clean payment-proof object owned by the actor and bound to the trip.
pub(crate) async fn verify_transfer_proof_file(
    tx: &sea_orm::DatabaseTransaction,
    proof_image_ref: &str,
    actor_user_id: &str,
    trip_id: &str,
) -> Result<(), StandardError> {
    use crate::models::_entities::file_objects;
    use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
    let file = file_objects::Entity::find()
        .filter(file_objects::Column::FileRef.eq(proof_image_ref.trim()))
        .one(tx)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::BadRequestCode("ERR_FILE_UPLOAD_INVALID".into()))?;
    if file.scan_state != "clean" {
        return Err(StandardError::BadRequestCode(
            "ERR_FILE_UPLOAD_INVALID".into(),
        ));
    }
    if file.kind != "payment_proof_image" {
        return Err(StandardError::BadRequestCode(
            "ERR_FILE_UPLOAD_INVALID".into(),
        ));
    }
    if file.owner_user_id.as_deref() != Some(actor_user_id) {
        return Err(StandardError::ForbiddenCode(
            "ERR_FILE_ACCESS_FORBIDDEN".into(),
        ));
    }
    // When the file is bound to a trip, it must match the answering trip.
    if let Some(context_id) = file.context_id.as_deref() {
        if file.context_type == "trip" && context_id != trip_id {
            return Err(StandardError::BadRequestCode(
                "ERR_FILE_UPLOAD_INVALID".into(),
            ));
        }
    }
    Ok(())
}

/// Normalize and validate the only two answers accepted by the wire contract.
pub(crate) fn normalized_answer(value: &str) -> Result<String, StandardError> {
    let answer = value.trim().to_ascii_lowercase();
    if matches!(answer.as_str(), "yes" | "no") {
        Ok(answer)
    } else {
        Err(StandardError::BadRequest("answer must be yes or no".into()))
    }
}

/// Require a non-empty client-generated idempotency field.
pub(crate) fn required(value: &str, field: &str) -> Result<String, StandardError> {
    let value = value.trim();
    if value.is_empty() {
        Err(StandardError::BadRequest(format!("{field} is required")))
    } else {
        Ok(value.to_string())
    }
}

/// Preserve optional note metadata in the payment proof JSON column.
pub(crate) fn proof_json(note: Option<&str>) -> String {
    serde_json::json!({"note": note.filter(|value| !value.trim().is_empty())}).to_string()
}

fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("payment handshake database failure: {error}"))
}
