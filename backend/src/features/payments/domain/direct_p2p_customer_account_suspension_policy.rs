//! Customer account suspension and recovery policy for Phase 13.
//!
//! Account transitions increment token_version and revoke refresh sessions
//! when suspension occurs. Violation evidence remains in the points policy;
//! this module owns only account state and reset markers.

use chrono::{DateTime, Utc};
use loco_rs::app::AppContext;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, Set, TransactionTrait,
};
use uuid::Uuid;

use crate::{
    controllers::error::StandardError,
    domain::driver_kyc_lifecycle_policy as kyc,
    models::_entities::{auth_audit_log, financial_audit, refresh_tokens, users},
};

/// Validate that an administrative target is a customer account.
pub(crate) async fn ensure_customer(
    db: &sea_orm::DatabaseConnection,
    customer_id: &str,
) -> Result<(), StandardError> {
    let user = users::Entity::find_by_id(customer_id)
        .one(db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("customer not found".into()))?;
    if user.role != "customer" {
        return Err(StandardError::BadRequest(
            "target user is not a customer".into(),
        ));
    }
    Ok(())
}

/// Manually suspend a customer and invalidate all current sessions.
pub(crate) async fn suspend_customer(
    ctx: &AppContext,
    admin_id: &str,
    customer_id: &str,
    reason: &str,
) -> Result<users::Model, StandardError> {
    let reason = required(reason, "reason")?;
    ensure_customer(&ctx.db, customer_id).await?;
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let customer = users::Entity::find_by_id(customer_id)
        .one(&tx)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("customer not found".into()))?;
    if customer.status == "suspended" {
        tx.rollback().await.map_err(database_error)?;
        return Ok(customer);
    }
    let now = Utc::now();
    let updated = suspend_inside_transaction(&tx, &customer, admin_id, &reason, &now).await?;
    kyc::audit(
        &tx,
        admin_id,
        "customer_account_suspended",
        serde_json::json!({"customer_id": customer_id, "reason": reason}),
    )
    .await?;
    tx.commit().await.map_err(database_error)?;
    Ok(updated)
}

/// Reactivate a customer and invalidate the old token version.
pub(crate) async fn reactivate_customer(
    ctx: &AppContext,
    admin_id: &str,
    customer_id: &str,
    reason: &str,
) -> Result<users::Model, StandardError> {
    let reason = required(reason, "reason")?;
    ensure_customer(&ctx.db, customer_id).await?;
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let customer = users::Entity::find_by_id(customer_id)
        .one(&tx)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("customer not found".into()))?;
    if customer.status == "active" {
        tx.rollback().await.map_err(database_error)?;
        return Ok(customer);
    }
    let now = Utc::now().naive_utc();
    let next_token_version = customer.token_version + 1;
    let mut active = customer.into_active_model();
    active.status = Set("active".into());
    active.token_version = Set(next_token_version);
    active.updated_at = Set(now);
    let updated = active.update(&tx).await.map_err(database_error)?;
    kyc::audit(
        &tx,
        admin_id,
        "customer_account_reactivated",
        serde_json::json!({"customer_id": customer_id, "reason": reason}),
    )
    .await?;
    tx.commit().await.map_err(database_error)?;
    Ok(updated)
}

/// Record a reset marker while retaining all historical append-only points.
pub(crate) async fn reset_violations(
    ctx: &AppContext,
    admin_id: &str,
    customer_id: &str,
    reason: &str,
) -> Result<(), StandardError> {
    let reason = required(reason, "reason")?;
    ensure_customer(&ctx.db, customer_id).await?;
    let tx = ctx.db.begin().await.map_err(database_error)?;
    auth_audit_log::ActiveModel {
        user_id: Set(Some(customer_id.to_string())),
        action: Set("customer_violation_points_reset".into()),
        ip_address: Set(String::new()),
        user_agent: Set(String::new()),
        request_id: Set(Uuid::new_v4().to_string()),
        payload_json: Set(serde_json::json!({"admin_id": admin_id, "reason": reason}).to_string()),
        created_at: Set(Utc::now().naive_utc()),
        ..Default::default()
    }
    .insert(&tx)
    .await
    .map_err(database_error)?;
    kyc::audit(
        &tx,
        admin_id,
        "customer_violation_points_reset",
        serde_json::json!({"customer_id": customer_id, "reason": reason}),
    )
    .await?;
    tx.commit().await.map_err(database_error)
}

/// Apply suspension state inside a caller-owned transaction.
pub(crate) async fn suspend_inside_transaction(
    tx: &sea_orm::DatabaseTransaction,
    customer: &users::Model,
    admin_id: &str,
    reason: &str,
    now: &DateTime<Utc>,
) -> Result<users::Model, StandardError> {
    let mut active = customer.clone().into_active_model();
    active.status = Set("suspended".into());
    active.token_version = Set(customer.token_version + 1);
    active.updated_at = Set(now.naive_utc());
    let updated = active.update(tx).await.map_err(database_error)?;
    let tokens = refresh_tokens::Entity::find()
        .filter(refresh_tokens::Column::UserId.eq(&customer.id))
        .filter(refresh_tokens::Column::RevokedAt.is_null())
        .all(tx)
        .await
        .map_err(database_error)?;
    for token in tokens {
        let mut active = token.into_active_model();
        active.revoked_at = Set(Some(now.naive_utc()));
        active.update(tx).await.map_err(database_error)?;
    }
    financial_audit::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        trip_id: Set(None),
        payment_id: Set(None),
        event_type: Set("customer_account_suspended".into()),
        actor_user_id: Set(Some(admin_id.to_string())),
        payload_json: Set(
            serde_json::json!({"customer_id": customer.id, "reason": reason}).to_string(),
        ),
        created_at: Set(now.to_rfc3339()),
    }
    .insert(tx)
    .await
    .map_err(database_error)?;
    Ok(updated)
}

fn required(value: &str, field: &str) -> Result<String, StandardError> {
    let value = value.trim();
    if value.is_empty() {
        Err(StandardError::BadRequest(format!("{field} is required")))
    } else {
        Ok(value.to_string())
    }
}

fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("customer account database failure: {error}"))
}
