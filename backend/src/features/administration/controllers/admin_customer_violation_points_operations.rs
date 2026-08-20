//! Admin customer Direct P2P violation-point and account-state endpoints.

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use loco_rs::app::AppContext;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    controllers::{
        auth::authentication_security_and_password_recovery as authorization, error::StandardError,
    },
    domain::{
        direct_p2p_customer_account_suspension_policy as account,
        direct_p2p_customer_violation_points_policy as violations,
    },
    models::_entities::{direct_p2p_violation_points, users},
};

const MANAGE_CUSTOMERS: i64 = 4;

#[derive(Debug, Deserialize)]
pub struct ViolationIncrementRequest {
    pub trip_id: Option<String>,
    pub points: i32,
    pub reason_code: String,
}

#[derive(Debug, Deserialize)]
pub struct CustomerAccountReasonRequest {
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct AdminCustomerViolation {
    pub id: String,
    pub user_id: String,
    pub trip_id: Option<String>,
    pub points: i32,
    pub reason_code: String,
    pub admin_id: String,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct CustomerAccountStatus {
    customer_id: String,
    status: String,
    token_version: i64,
}

#[derive(Debug, Serialize)]
pub struct ApiEnvelope<T> {
    data: T,
    request_id: String,
}

/// List append-only violation evidence for one customer.
pub async fn list_violations(
    Path(customer_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<Json<ApiEnvelope<Vec<AdminCustomerViolation>>>, StandardError> {
    authorization::require_admin_permission(&ctx, &headers, MANAGE_CUSTOMERS).await?;
    let items = violations::list_violations(&ctx, &customer_id)
        .await?
        .into_iter()
        .map(AdminCustomerViolation::from)
        .collect();
    Ok(Json(envelope(items)))
}

/// Add points from a documented disputed trip and allow threshold suspension.
pub async fn increment_violations(
    Path(customer_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<ViolationIncrementRequest>,
) -> Result<Json<ApiEnvelope<AdminCustomerViolation>>, StandardError> {
    let admin = authorization::require_admin_permission(&ctx, &headers, MANAGE_CUSTOMERS).await?;
    let point = violations::increment_violations(
        &ctx,
        &admin.id,
        &customer_id,
        body.trip_id.as_deref(),
        body.points,
        &body.reason_code,
    )
    .await?;
    Ok(Json(envelope(AdminCustomerViolation::from(point))))
}

/// Manually suspend a customer and invalidate all active sessions.
pub async fn suspend_customer(
    Path(customer_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<CustomerAccountReasonRequest>,
) -> Result<Json<ApiEnvelope<CustomerAccountStatus>>, StandardError> {
    let admin = authorization::require_admin_permission(&ctx, &headers, MANAGE_CUSTOMERS).await?;
    let user = account::suspend_customer(&ctx, &admin.id, &customer_id, &body.reason).await?;
    Ok(Json(envelope(CustomerAccountStatus::from_user(user))))
}

/// Reactivate a customer after administrative review.
pub async fn reactivate_customer(
    Path(customer_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<CustomerAccountReasonRequest>,
) -> Result<Json<ApiEnvelope<CustomerAccountStatus>>, StandardError> {
    let admin = authorization::require_admin_permission(&ctx, &headers, MANAGE_CUSTOMERS).await?;
    let user = account::reactivate_customer(&ctx, &admin.id, &customer_id, &body.reason).await?;
    Ok(Json(envelope(CustomerAccountStatus::from_user(user))))
}

/// Append a reset marker so future points start a fresh violation balance.
pub async fn reset_violations(
    Path(customer_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<CustomerAccountReasonRequest>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, StandardError> {
    let admin = authorization::require_admin_permission(&ctx, &headers, MANAGE_CUSTOMERS).await?;
    account::reset_violations(&ctx, &admin.id, &customer_id, &body.reason).await?;
    Ok(Json(envelope(serde_json::json!({
        "customer_id": customer_id,
        "status": "reset",
    }))))
}

impl From<direct_p2p_violation_points::Model> for AdminCustomerViolation {
    /// Project one immutable violation row to the admin contract.
    fn from(value: direct_p2p_violation_points::Model) -> Self {
        Self {
            id: value.id,
            user_id: value.user_id,
            trip_id: value.trip_id,
            points: value.points,
            reason_code: value.reason_code,
            admin_id: value.admin_id,
            created_at: value.created_at,
        }
    }
}

impl CustomerAccountStatus {
    /// Project account state without exposing password or session secrets.
    fn from_user(user: users::Model) -> Self {
        Self {
            customer_id: user.id,
            status: user.status,
            token_version: user.token_version,
        }
    }
}

fn envelope<T: Serialize>(data: T) -> ApiEnvelope<T> {
    ApiEnvelope {
        data,
        request_id: Uuid::new_v4().to_string(),
    }
}
