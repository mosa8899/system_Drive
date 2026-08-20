//! Administrative Direct P2P dispute and payment-console policy.
//!
//! The policy enforces the dispute FSM, writes financial/auth audit rows, and
//! records which payment fields an administrator accessed. It never mutates
//! the immutable handshake answers or performs a money movement.

use chrono::Utc;
use loco_rs::app::AppContext;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, QueryOrder, Set,
    TransactionTrait,
};
use uuid::Uuid;

use crate::{
    controllers::error::StandardError,
    domain::driver_kyc_lifecycle_policy as kyc,
    models::_entities::{direct_p2p_visibility_audit, dispute_tickets, financial_audit, payments},
};

/// Load disputes newest-first and append visibility records for every row.
pub(crate) async fn list_disputes(
    ctx: &AppContext,
    admin_id: &str,
    status: Option<&str>,
) -> Result<Vec<dispute_tickets::Model>, StandardError> {
    let mut query =
        dispute_tickets::Entity::find().order_by_desc(dispute_tickets::Column::CreatedAt);
    if let Some(status) = status.filter(|value| !value.trim().is_empty()) {
        query = query.filter(dispute_tickets::Column::Status.eq(status));
    }
    let disputes = query.all(&ctx.db).await.map_err(database_error)?;
    record_visibility_for_disputes(&ctx.db, admin_id, "admin", &disputes).await?;
    Ok(disputes)
}

/// Load direct-payment rows newest-first and audit the visible admin fields.
pub(crate) async fn list_direct_payments(
    ctx: &AppContext,
    admin_id: &str,
    status: Option<&str>,
) -> Result<Vec<payments::Model>, StandardError> {
    let mut query = payments::Entity::find().order_by_desc(payments::Column::CreatedAt);
    if let Some(status) = status.filter(|value| !value.trim().is_empty()) {
        query = query.filter(payments::Column::PaymentState.eq(status));
    }
    let payments = query.all(&ctx.db).await.map_err(database_error)?;
    let tx = ctx.db.begin().await.map_err(database_error)?;
    for payment in &payments {
        direct_p2p_visibility_audit::ActiveModel {
            id: Set(Uuid::new_v4().to_string()),
            trip_id: Set(payment.trip_id.clone()),
            viewer_user_id: Set(admin_id.to_string()),
            viewer_role: Set("admin".into()),
            visible_fields_json: Set(visible_payment_fields()),
            accessed_at: Set(Utc::now().to_rfc3339()),
        }
        .insert(&tx)
        .await
        .map_err(database_error)?;
    }
    tx.commit().await.map_err(database_error)?;
    Ok(payments)
}

/// Assign an open dispute to one administrator; replay by that admin is safe.
pub(crate) async fn assign_dispute(
    ctx: &AppContext,
    admin_id: &str,
    dispute_id: &str,
) -> Result<dispute_tickets::Model, StandardError> {
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let dispute = load_dispute(&tx, dispute_id).await?;
    if is_terminal(&dispute.status) {
        return Err(StandardError::Conflict(
            "ERR_DISPUTE_ALREADY_RESOLVED".into(),
        ));
    }
    if dispute.status == "assigned" && dispute.assigned_admin_id.as_deref() == Some(admin_id) {
        tx.rollback().await.map_err(database_error)?;
        return Ok(dispute);
    }
    if dispute.status != "open" {
        return Err(StandardError::Conflict(
            "ERR_PAYMENT_HANDSHAKE_INVALID_STATE".into(),
        ));
    }
    let now = Utc::now().to_rfc3339();
    let mut active = dispute.into_active_model();
    active.status = Set("assigned".into());
    active.assigned_admin_id = Set(Some(admin_id.to_string()));
    let updated = active.update(&tx).await.map_err(database_error)?;
    audit_dispute_change(
        &tx,
        &updated,
        admin_id,
        "dispute_assigned",
        serde_json::json!({"assigned_admin_id": admin_id}),
        &now,
    )
    .await?;
    tx.commit().await.map_err(database_error)?;
    Ok(updated)
}

/// Resolve an assigned dispute once with a canonical terminal state.
pub(crate) async fn resolve_dispute(
    ctx: &AppContext,
    admin_id: &str,
    dispute_id: &str,
    status: &str,
    resolution_code: &str,
    resolution_notes: &str,
) -> Result<dispute_tickets::Model, StandardError> {
    if !matches!(
        status,
        "resolved_driver_favor" | "resolved_customer_favor" | "dismissed"
    ) {
        return Err(StandardError::BadRequest(
            "status must be a canonical dispute resolution state".into(),
        ));
    }
    required(resolution_code, "resolution_code")?;
    required(resolution_notes, "resolution_notes")?;
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let dispute = load_dispute(&tx, dispute_id).await?;
    if is_terminal(&dispute.status) {
        return Err(StandardError::Conflict(
            "ERR_DISPUTE_ALREADY_RESOLVED".into(),
        ));
    }
    if dispute.status != "assigned" {
        return Err(StandardError::Conflict(
            "ERR_PAYMENT_HANDSHAKE_INVALID_STATE".into(),
        ));
    }
    if dispute.assigned_admin_id.as_deref() != Some(admin_id) {
        return Err(StandardError::Forbidden(
            "dispute is assigned to another administrator".into(),
        ));
    }
    let now = Utc::now().to_rfc3339();
    let mut active = dispute.into_active_model();
    active.status = Set(status.to_string());
    active.resolution_code = Set(Some(resolution_code.trim().to_string()));
    active.resolution_notes = Set(Some(resolution_notes.trim().to_string()));
    active.closed_at = Set(Some(now.clone()));
    let updated = active.update(&tx).await.map_err(database_error)?;
    audit_dispute_change(
        &tx,
        &updated,
        admin_id,
        "payment_dispute_resolved",
        serde_json::json!({
            "status": status,
            "resolution_code": resolution_code,
            "resolution_notes": resolution_notes,
        }),
        &now,
    )
    .await?;
    tx.commit().await.map_err(database_error)?;
    Ok(updated)
}

async fn load_dispute(
    db: &sea_orm::DatabaseTransaction,
    dispute_id: &str,
) -> Result<dispute_tickets::Model, StandardError> {
    dispute_tickets::Entity::find_by_id(dispute_id)
        .one(db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("dispute not found".into()))
}

async fn record_visibility_for_disputes(
    db: &sea_orm::DatabaseConnection,
    admin_id: &str,
    role: &str,
    disputes: &[dispute_tickets::Model],
) -> Result<(), StandardError> {
    let tx = db.begin().await.map_err(database_error)?;
    for dispute in disputes {
        direct_p2p_visibility_audit::ActiveModel {
            id: Set(Uuid::new_v4().to_string()),
            trip_id: Set(dispute.trip_id.clone()),
            viewer_user_id: Set(admin_id.to_string()),
            viewer_role: Set(role.to_string()),
            visible_fields_json: Set(visible_dispute_fields()),
            accessed_at: Set(Utc::now().to_rfc3339()),
        }
        .insert(&tx)
        .await
        .map_err(database_error)?;
    }
    tx.commit().await.map_err(database_error)
}

async fn audit_dispute_change(
    tx: &sea_orm::DatabaseTransaction,
    dispute: &dispute_tickets::Model,
    admin_id: &str,
    event_type: &str,
    payload: serde_json::Value,
    now: &str,
) -> Result<(), StandardError> {
    financial_audit::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        trip_id: Set(Some(dispute.trip_id.clone())),
        payment_id: Set(dispute.payment_id.clone()),
        event_type: Set(event_type.to_string()),
        actor_user_id: Set(Some(admin_id.to_string())),
        payload_json: Set(payload.to_string()),
        created_at: Set(now.to_string()),
    }
    .insert(tx)
    .await
    .map_err(database_error)?;
    kyc::audit(tx, admin_id, event_type, payload).await
}

fn is_terminal(status: &str) -> bool {
    matches!(
        status,
        "resolved_driver_favor" | "resolved_customer_favor" | "dismissed"
    )
}

fn required(value: &str, field: &str) -> Result<(), StandardError> {
    if value.trim().is_empty() {
        Err(StandardError::BadRequest(format!("{field} is required")))
    } else {
        Ok(())
    }
}

fn visible_dispute_fields() -> String {
    serde_json::json!([
        "trip_id",
        "payment_id",
        "status",
        "evidence_refs",
        "resolution"
    ])
    .to_string()
}

fn visible_payment_fields() -> String {
    serde_json::json!([
        "settlement_method",
        "payment_state",
        "answers",
        "proof_refs",
        "audit"
    ])
    .to_string()
}

fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("direct P2P dispute database failure: {error}"))
}
