//! Administrative break-policy endpoints with atomic change audit records.

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    response::IntoResponse,
    Json,
};
use chrono::Utc;
use loco_rs::app::AppContext;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseTransaction, EntityTrait, IntoActiveModel, QueryFilter,
    QueryOrder, Set, TransactionTrait,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    controllers::{
        administrative_settings_management::sync_runtime_settings,
        auth::authentication_security_and_password_recovery as authorization, error::StandardError,
    },
    models::_entities::{auth_audit_log, break_policies},
};

const MANAGE_SETTINGS: i64 = 32;

#[derive(Debug, Clone, Deserialize)]
pub struct AdminBreakPolicyUpsertRequest {
    pub break_kind: String,
    pub default_duration_minutes: i32,
    pub max_duration_minutes: i32,
    pub max_daily_count: i32,
    pub reason: String,
}

#[derive(Debug, Deserialize)]
pub struct AdminBreakPolicyDisableRequest {
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct AdminBreakPolicy {
    pub id: String,
    pub break_kind: String,
    pub default_duration_minutes: i32,
    pub max_duration_minutes: i32,
    pub max_daily_count: i32,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_by_admin_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_by_admin_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disabled_at: Option<String>,
}

#[derive(Debug, Serialize)]
struct ApiEnvelope<T> {
    data: T,
    request_id: String,
}

fn envelope<T>(data: T) -> ApiEnvelope<T> {
    ApiEnvelope {
        data,
        request_id: Uuid::new_v4().to_string(),
    }
}

fn break_policy_dto(policy: break_policies::Model) -> AdminBreakPolicy {
    AdminBreakPolicy {
        id: policy.id,
        break_kind: policy.break_kind,
        default_duration_minutes: policy.default_duration_minutes,
        max_duration_minutes: policy.max_duration_minutes,
        max_daily_count: policy.max_daily_count,
        status: policy.status,
        created_by_admin_id: policy.created_by_admin_id,
        updated_by_admin_id: policy.updated_by_admin_id,
        reason: (!policy.reason.is_empty()).then_some(policy.reason),
        created_at: policy.created_at.to_string(),
        updated_at: policy.updated_at.to_string(),
        disabled_at: policy.disabled_at.map(|value| value.to_string()),
    }
}

fn require_reason(reason: &str) -> Result<(), StandardError> {
    if reason.trim().is_empty() {
        return Err(StandardError::BadRequest(
            "a non-empty reason is required".into(),
        ));
    }
    Ok(())
}

fn validate_break_policy(body: &AdminBreakPolicyUpsertRequest) -> Result<(), StandardError> {
    if !matches!(
        body.break_kind.as_str(),
        "prayer" | "fuel" | "lunch" | "personal"
    ) {
        return Err(StandardError::BadRequest("invalid break kind".into()));
    }
    if body.default_duration_minutes <= 0
        || body.max_duration_minutes < body.default_duration_minutes
        || body.max_daily_count <= 0
    {
        return Err(StandardError::BadRequest(
            "invalid break policy limits".into(),
        ));
    }
    require_reason(&body.reason)
}

async fn record_break_policy_audit(
    transaction: &DatabaseTransaction,
    admin_id: &str,
    action: &str,
    policy: &break_policies::Model,
) -> Result<(), StandardError> {
    auth_audit_log::ActiveModel {
        user_id: Set(Some(admin_id.to_string())),
        action: Set(action.to_string()),
        ip_address: Set("administrative-api".into()),
        user_agent: Set(String::new()),
        request_id: Set(Uuid::new_v4().to_string()),
        payload_json: Set(serde_json::json!({
            "policy_id": policy.id,
            "break_kind": policy.break_kind,
            "reason": policy.reason,
            "status": policy.status,
        })
        .to_string()),
        created_at: Set(Utc::now().naive_utc()),
        ..Default::default()
    }
    .insert(transaction)
    .await
    .map_err(|error| {
        StandardError::InternalServerError(format!("audit break policy change: {error}"))
    })?;
    Ok(())
}

pub async fn list_break_policies(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    authorization::require_admin_permission(&ctx, &headers, MANAGE_SETTINGS).await?;
    let policies = break_policies::Entity::find()
        .order_by_asc(break_policies::Column::BreakKind)
        .all(&ctx.db)
        .await
        .map_err(|error| {
            StandardError::InternalServerError(format!("list break policies: {error}"))
        })?;
    Ok(Json(envelope(
        policies
            .into_iter()
            .map(break_policy_dto)
            .collect::<Vec<_>>(),
    )))
}

pub async fn create_break_policy(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<AdminBreakPolicyUpsertRequest>,
) -> Result<impl IntoResponse, StandardError> {
    validate_break_policy(&body)?;
    let admin = authorization::require_admin_permission(&ctx, &headers, MANAGE_SETTINGS).await?;
    let existing = break_policies::Entity::find()
        .filter(break_policies::Column::BreakKind.eq(&body.break_kind))
        .filter(break_policies::Column::Status.eq("active"))
        .one(&ctx.db)
        .await
        .map_err(|error| {
            StandardError::InternalServerError(format!("find break policy: {error}"))
        })?;
    if existing.is_some() {
        return Err(StandardError::BadRequest(
            "an active policy already exists for this break kind".into(),
        ));
    }
    let transaction = ctx.db.begin().await.map_err(|error| {
        StandardError::InternalServerError(format!("begin break-policy transaction: {error}"))
    })?;
    let now = Utc::now().naive_utc();
    let policy = break_policies::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        break_kind: Set(body.break_kind),
        default_duration_minutes: Set(body.default_duration_minutes),
        max_duration_minutes: Set(body.max_duration_minutes),
        max_daily_count: Set(body.max_daily_count),
        status: Set("active".into()),
        created_by_admin_id: Set(Some(admin.id.clone())),
        updated_by_admin_id: Set(Some(admin.id.clone())),
        reason: Set(body.reason),
        created_at: Set(now),
        updated_at: Set(now),
        disabled_at: Set(None),
    }
    .insert(&transaction)
    .await
    .map_err(|error| StandardError::InternalServerError(format!("create break policy: {error}")))?;
    record_break_policy_audit(&transaction, &admin.id, "break_policy_created", &policy).await?;
    transaction.commit().await.map_err(|error| {
        StandardError::InternalServerError(format!("commit break-policy transaction: {error}"))
    })?;
    sync_runtime_settings(&ctx).await?;
    Ok(Json(envelope(break_policy_dto(policy))))
}

pub async fn update_break_policy(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(policy_id): Path<String>,
    Json(body): Json<AdminBreakPolicyUpsertRequest>,
) -> Result<impl IntoResponse, StandardError> {
    validate_break_policy(&body)?;
    let admin = authorization::require_admin_permission(&ctx, &headers, MANAGE_SETTINGS).await?;
    let existing = break_policies::Entity::find_by_id(&policy_id)
        .one(&ctx.db)
        .await
        .map_err(|error| StandardError::InternalServerError(format!("load break policy: {error}")))?
        .ok_or_else(|| StandardError::NotFound("break policy not found".into()))?;
    if existing.status != "active" || existing.break_kind != body.break_kind {
        return Err(StandardError::BadRequest(
            "only an active policy of the same break kind can be updated".into(),
        ));
    }
    let transaction = ctx.db.begin().await.map_err(|error| {
        StandardError::InternalServerError(format!("begin break-policy transaction: {error}"))
    })?;
    let mut policy = existing.into_active_model();
    policy.default_duration_minutes = Set(body.default_duration_minutes);
    policy.max_duration_minutes = Set(body.max_duration_minutes);
    policy.max_daily_count = Set(body.max_daily_count);
    policy.updated_by_admin_id = Set(Some(admin.id.clone()));
    policy.updated_at = Set(Utc::now().naive_utc());
    policy.reason = Set(body.reason);
    let policy = policy.update(&transaction).await.map_err(|error| {
        StandardError::InternalServerError(format!("update break policy: {error}"))
    })?;
    record_break_policy_audit(&transaction, &admin.id, "break_policy_updated", &policy).await?;
    transaction.commit().await.map_err(|error| {
        StandardError::InternalServerError(format!("commit break-policy transaction: {error}"))
    })?;
    sync_runtime_settings(&ctx).await?;
    Ok(Json(envelope(break_policy_dto(policy))))
}

pub async fn disable_break_policy(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(policy_id): Path<String>,
    Json(body): Json<AdminBreakPolicyDisableRequest>,
) -> Result<impl IntoResponse, StandardError> {
    require_reason(&body.reason)?;
    let admin = authorization::require_admin_permission(&ctx, &headers, MANAGE_SETTINGS).await?;
    let existing = break_policies::Entity::find_by_id(&policy_id)
        .one(&ctx.db)
        .await
        .map_err(|error| StandardError::InternalServerError(format!("load break policy: {error}")))?
        .ok_or_else(|| StandardError::NotFound("break policy not found".into()))?;
    if existing.status != "active" {
        return Err(StandardError::BadRequest(
            "break policy is already disabled".into(),
        ));
    }
    let transaction = ctx.db.begin().await.map_err(|error| {
        StandardError::InternalServerError(format!("begin break-policy transaction: {error}"))
    })?;
    let now = Utc::now().naive_utc();
    let mut policy = existing.into_active_model();
    policy.status = Set("disabled".into());
    policy.updated_by_admin_id = Set(Some(admin.id.clone()));
    policy.updated_at = Set(now);
    policy.disabled_at = Set(Some(now));
    policy.reason = Set(body.reason);
    let policy = policy.update(&transaction).await.map_err(|error| {
        StandardError::InternalServerError(format!("disable break policy: {error}"))
    })?;
    record_break_policy_audit(&transaction, &admin.id, "break_policy_disabled", &policy).await?;
    transaction.commit().await.map_err(|error| {
        StandardError::InternalServerError(format!("commit break-policy transaction: {error}"))
    })?;
    sync_runtime_settings(&ctx).await?;
    Ok(Json(envelope(break_policy_dto(policy))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn break_policy_limits_and_reason_are_validated() {
        let invalid = AdminBreakPolicyUpsertRequest {
            break_kind: "fuel".into(),
            default_duration_minutes: 30,
            max_duration_minutes: 15,
            max_daily_count: 0,
            reason: String::new(),
        };
        assert!(validate_break_policy(&invalid).is_err());
    }
}
