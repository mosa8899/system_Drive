//! REST handlers for customer/driver Direct P2P payment answers.
//!
//! Handlers only authenticate, delegate the FSM transaction, publish committed
//! event descriptors, and shape the canonical success envelope.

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
        auth::authentication_security_and_password_recovery as security, error::StandardError,
    },
    domain::direct_p2p_payment_handshake_and_dispute_policy as payment,
    ws::publish_dispatch_event,
};

/// Wire request shared by both answer endpoints; driver-only fields are
/// ignored by the domain policy and customer proof fields are optional.
#[derive(Debug, Deserialize)]
pub struct PaymentAnswerRequest {
    pub answer: String,
    pub client_request_id: String,
    #[serde(default)]
    pub external_ref_id: Option<String>,
    #[serde(default)]
    pub proof_image_ref: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

/// `PaymentHandshakeStatusDTO` returned after every accepted answer.
#[derive(Debug, Serialize)]
pub struct PaymentHandshakeStatus {
    pub trip_id: String,
    pub settlement_method: String,
    pub payment_state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub customer_answer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub driver_answer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dispute_ticket_id: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
pub struct ApiEnvelope<T> {
    data: T,
    request_id: String,
}

/// Accept one customer answer and publish the resulting payment event.
pub async fn customer_answer(
    Path(trip_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<PaymentAnswerRequest>,
) -> Result<Json<ApiEnvelope<PaymentHandshakeStatus>>, StandardError> {
    let actor = security::authenticated_user(&ctx, &headers).await?;
    if actor.role != "customer" {
        return Err(StandardError::Forbidden("customer role required".into()));
    }
    let outcome = payment::answer_customer(
        &ctx,
        &actor.id,
        &trip_id,
        &body.answer,
        &body.client_request_id,
        body.external_ref_id.as_deref(),
        body.proof_image_ref.as_deref(),
        body.note.as_deref(),
    )
    .await?;
    publish_events(&ctx, &outcome.events);
    Ok(Json(envelope(PaymentHandshakeStatus::from_payment(
        outcome.payment,
    ))))
}

/// Accept one driver answer and publish the resulting payment event.
pub async fn driver_answer(
    Path(trip_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<PaymentAnswerRequest>,
) -> Result<Json<ApiEnvelope<PaymentHandshakeStatus>>, StandardError> {
    let actor = security::authenticated_user(&ctx, &headers).await?;
    if actor.role != "driver" {
        return Err(StandardError::Forbidden("driver role required".into()));
    }
    let outcome = payment::answer_driver(
        &ctx,
        &actor.id,
        &trip_id,
        &body.answer,
        &body.client_request_id,
        body.note.as_deref(),
    )
    .await?;
    publish_events(&ctx, &outcome.events);
    Ok(Json(envelope(PaymentHandshakeStatus::from_payment(
        outcome.payment,
    ))))
}

impl PaymentHandshakeStatus {
    /// Project the durable payment row without exposing proof JSON internals.
    fn from_payment(payment: crate::models::_entities::payments::Model) -> Self {
        Self {
            trip_id: payment.trip_id,
            settlement_method: payment.settlement_method,
            payment_state: payment.payment_state,
            customer_answer: payment.customer_answer,
            driver_answer: payment.driver_answer,
            dispute_ticket_id: payment.dispute_ticket_id,
            updated_at: payment.updated_at,
        }
    }
}

fn publish_events(
    ctx: &AppContext,
    events: &[crate::domain::dispatch_matching_and_offer_timeout_policy::DispatchEvent],
) {
    for event in events {
        publish_dispatch_event(ctx, event);
    }
}

fn envelope<T: Serialize>(data: T) -> ApiEnvelope<T> {
    ApiEnvelope {
        data,
        request_id: Uuid::new_v4().to_string(),
    }
}
