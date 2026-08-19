//! Admin Direct P2P dispute and payment-console endpoints.
//!
//! Every route is permission-gated and delegates state transitions plus
//! visibility auditing to the domain policy.

use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    Json,
};
use loco_rs::app::AppContext;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

use crate::{
    controllers::{
        auth::authentication_security_and_password_recovery as authorization, error::StandardError,
    },
    domain::direct_p2p_dispute_management_policy as disputes,
    models::_entities::{dispute_tickets, payments},
};

const MANAGE_DISPUTES: i64 = 64;

#[derive(Debug, Deserialize)]
pub struct AdminDisputeDecisionRequest {
    pub status: String,
    pub resolution_code: String,
    pub resolution_notes: String,
}

#[derive(Debug, Serialize)]
pub struct AdminDisputeTicket {
    pub id: String,
    pub trip_id: String,
    pub payment_id: Option<String>,
    pub status: String,
    pub opened_by_user_id: String,
    pub assigned_admin_id: Option<String>,
    pub resolution_code: Option<String>,
    pub resolution_notes: Option<String>,
    pub created_at: String,
    pub closed_at: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct AdminDirectPayment {
    pub id: String,
    pub trip_id: String,
    pub settlement_method: String,
    pub payment_state: String,
    pub customer_answer: Option<String>,
    pub driver_answer: Option<String>,
    pub external_ref_id: Option<String>,
    pub proof_image_ref: Option<String>,
    pub dispute_ticket_id: Option<String>,
    pub commission_rate: String,
    pub platform_collected_amount: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
pub struct ApiEnvelope<T> {
    data: T,
    request_id: String,
}

/// List disputes and record the exact admin-visible payment fields.
pub async fn list_disputes(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<ApiEnvelope<Vec<AdminDisputeTicket>>>, StandardError> {
    let admin = authorization::require_admin_permission(&ctx, &headers, MANAGE_DISPUTES).await?;
    let items = disputes::list_disputes(&ctx, &admin.id, query.get("status").map(String::as_str))
        .await?
        .into_iter()
        .map(AdminDisputeTicket::from)
        .collect();
    Ok(Json(envelope(items)))
}

/// Assign an open dispute to the authenticated administrator.
pub async fn assign_dispute(
    Path(dispute_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<Json<ApiEnvelope<AdminDisputeTicket>>, StandardError> {
    let admin = authorization::require_admin_permission(&ctx, &headers, MANAGE_DISPUTES).await?;
    let dispute = disputes::assign_dispute(&ctx, &admin.id, &dispute_id).await?;
    Ok(Json(envelope(AdminDisputeTicket::from(dispute))))
}

/// Resolve an assigned dispute through one canonical terminal state.
pub async fn resolve_dispute(
    Path(dispute_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<AdminDisputeDecisionRequest>,
) -> Result<Json<ApiEnvelope<AdminDisputeTicket>>, StandardError> {
    let admin = authorization::require_admin_permission(&ctx, &headers, MANAGE_DISPUTES).await?;
    let dispute = disputes::resolve_dispute(
        &ctx,
        &admin.id,
        &dispute_id,
        &body.status,
        &body.resolution_code,
        &body.resolution_notes,
    )
    .await?;
    Ok(Json(envelope(AdminDisputeTicket::from(dispute))))
}

/// List direct payment handshakes for the admin Direct P2P console.
pub async fn list_direct_payments(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<ApiEnvelope<Vec<AdminDirectPayment>>>, StandardError> {
    let admin = authorization::require_admin_permission(&ctx, &headers, MANAGE_DISPUTES).await?;
    let items =
        disputes::list_direct_payments(&ctx, &admin.id, query.get("status").map(String::as_str))
            .await?
            .into_iter()
            .map(AdminDirectPayment::from)
            .collect();
    Ok(Json(envelope(items)))
}

impl From<dispute_tickets::Model> for AdminDisputeTicket {
    /// Convert a dispute entity to the non-sensitive admin DTO.
    fn from(value: dispute_tickets::Model) -> Self {
        Self {
            id: value.id,
            trip_id: value.trip_id,
            payment_id: value.payment_id,
            status: value.status,
            opened_by_user_id: value.opened_by_user_id,
            assigned_admin_id: value.assigned_admin_id,
            resolution_code: value.resolution_code,
            resolution_notes: value.resolution_notes,
            created_at: value.created_at,
            closed_at: value.closed_at,
        }
    }
}

impl From<payments::Model> for AdminDirectPayment {
    /// Convert a payment entity while excluding internal proof JSON.
    fn from(value: payments::Model) -> Self {
        Self {
            id: value.id,
            trip_id: value.trip_id,
            settlement_method: value.settlement_method,
            payment_state: value.payment_state,
            customer_answer: value.customer_answer,
            driver_answer: value.driver_answer,
            external_ref_id: value.external_ref_id,
            proof_image_ref: value.proof_image_ref,
            dispute_ticket_id: value.dispute_ticket_id,
            commission_rate: value.commission_rate,
            platform_collected_amount: value.platform_collected_amount,
            created_at: value.created_at,
            updated_at: value.updated_at,
        }
    }
}

fn envelope<T: Serialize>(data: T) -> ApiEnvelope<T> {
    ApiEnvelope {
        data,
        request_id: Uuid::new_v4().to_string(),
    }
}
