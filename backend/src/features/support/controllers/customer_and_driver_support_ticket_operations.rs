//! Customer and driver REST endpoints for their own support tickets.
//!
//! This transport surface is intentionally shared because the two roles have
//! identical owner-only permissions; the domain policy still validates any
//! optional trip association against the actor's specific role.

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    response::IntoResponse,
    Json,
};
use loco_rs::app::AppContext;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    controllers::{
        auth::authentication_security_and_password_recovery as security, error::StandardError,
    },
    domain::{
        support_ticket_lifecycle_policy as policy,
        trip_message_aes_gcm_encryption::TripMessageCipher,
    },
};

/// Creation payload shared by customer and driver ticket routes.
#[derive(Debug, Deserialize)]
pub(crate) struct SupportTicketCreateRequest {
    subject: String,
    category: String,
    priority: String,
    body: String,
    #[serde(default)]
    trip_id: Option<String>,
    #[serde(default)]
    client_request_id: Option<String>,
}

/// Reply payload uses client message identifiers for offline replay safety.
#[derive(Debug, Deserialize)]
pub(crate) struct SupportTicketMessageCreateRequest {
    body: String,
    client_message_id: String,
    #[serde(default)]
    parent_message_id: Option<String>,
}

/// Canonical success envelope for all operation responses.
#[derive(Debug, Serialize)]
struct ApiEnvelope<T> {
    data: T,
    request_id: String,
}
/// Contract-compatible page response with fixed, single-page operational lists.
#[derive(Debug, Serialize)]
struct Paged<T> {
    items: Vec<T>,
    page: u64,
    page_size: u64,
    total_items: u64,
    total_pages: u64,
}

/// `POST /api/v1/customer/support-tickets`.
pub(crate) async fn customer_create(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<SupportTicketCreateRequest>,
) -> Result<impl IntoResponse, StandardError> {
    create(ctx, headers, body, "customer").await
}
/// `POST /api/v1/driver/support-tickets`.
pub(crate) async fn driver_create(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<SupportTicketCreateRequest>,
) -> Result<impl IntoResponse, StandardError> {
    create(ctx, headers, body, "driver").await
}
/// `GET /api/v1/customer/support-tickets`.
pub(crate) async fn customer_list(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    list(ctx, headers, "customer").await
}
/// `GET /api/v1/driver/support-tickets`.
pub(crate) async fn driver_list(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    list(ctx, headers, "driver").await
}
/// `GET /api/v1/customer/support-tickets/{ticket_id}`.
pub(crate) async fn customer_get(
    Path(ticket_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    get(ctx, headers, ticket_id, "customer").await
}
/// `GET /api/v1/driver/support-tickets/{ticket_id}`.
pub(crate) async fn driver_get(
    Path(ticket_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    get(ctx, headers, ticket_id, "driver").await
}
/// `GET /api/v1/customer/support-tickets/{ticket_id}/messages`.
pub(crate) async fn customer_messages(
    Path(ticket_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    messages(ctx, headers, ticket_id, "customer").await
}
/// `GET /api/v1/driver/support-tickets/{ticket_id}/messages`.
pub(crate) async fn driver_messages(
    Path(ticket_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    messages(ctx, headers, ticket_id, "driver").await
}
/// `POST /api/v1/customer/support-tickets/{ticket_id}/messages`.
pub(crate) async fn customer_reply(
    Path(ticket_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<SupportTicketMessageCreateRequest>,
) -> Result<impl IntoResponse, StandardError> {
    reply(ctx, headers, ticket_id, body, "customer").await
}
/// `POST /api/v1/driver/support-tickets/{ticket_id}/messages`.
pub(crate) async fn driver_reply(
    Path(ticket_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<SupportTicketMessageCreateRequest>,
) -> Result<impl IntoResponse, StandardError> {
    reply(ctx, headers, ticket_id, body, "driver").await
}
/// `POST /api/v1/customer/support-tickets/{ticket_id}/reopen`.
pub(crate) async fn customer_reopen(
    Path(ticket_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    reopen(ctx, headers, ticket_id, "customer").await
}
/// `POST /api/v1/driver/support-tickets/{ticket_id}/reopen`.
pub(crate) async fn driver_reopen(
    Path(ticket_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    reopen(ctx, headers, ticket_id, "driver").await
}

/// Creates the ticket through a role-checked shared transport path.
async fn create(
    ctx: AppContext,
    headers: HeaderMap,
    body: SupportTicketCreateRequest,
    expected_role: &str,
) -> Result<impl IntoResponse, StandardError> {
    let actor = actor(&ctx, &headers, expected_role).await?;
    let cipher = cipher(&ctx)?;
    let ticket = policy::create_ticket(
        &ctx.db,
        &cipher,
        policy::SupportTicketCreateInput {
            actor_id: &actor.id,
            actor_role: &actor.role,
            subject: &body.subject,
            category: &body.category,
            priority: &body.priority,
            body: &body.body,
            trip_id: body.trip_id.as_deref(),
            client_request_id: body.client_request_id.as_deref(),
        },
    )
    .await?;
    Ok(Json(envelope(ticket)))
}
/// Lists owner-only tickets and wraps them in the standardized page shape.
async fn list(
    ctx: AppContext,
    headers: HeaderMap,
    expected_role: &str,
) -> Result<impl IntoResponse, StandardError> {
    let actor = actor(&ctx, &headers, expected_role).await?;
    let items = policy::list_owned_tickets(&ctx.db, &actor.id).await?;
    let total_items = items.len() as u64;
    Ok(Json(envelope(Paged {
        items,
        page: 1,
        page_size: total_items.max(1),
        total_items,
        total_pages: 1,
    })))
}
/// Loads one creator-owned ticket.
async fn get(
    ctx: AppContext,
    headers: HeaderMap,
    ticket_id: String,
    expected_role: &str,
) -> Result<impl IntoResponse, StandardError> {
    let actor = actor(&ctx, &headers, expected_role).await?;
    Ok(Json(envelope(policy::ticket_dto(
        policy::owned_ticket(&ctx.db, &actor.id, &ticket_id).await?,
    ))))
}
/// Lists decrypted messages only after ticket ownership has been validated.
async fn messages(
    ctx: AppContext,
    headers: HeaderMap,
    ticket_id: String,
    expected_role: &str,
) -> Result<impl IntoResponse, StandardError> {
    let actor = actor(&ctx, &headers, expected_role).await?;
    let items = policy::list_owned_messages(&ctx.db, &cipher(&ctx)?, &actor.id, &ticket_id).await?;
    let total_items = items.len() as u64;
    Ok(Json(envelope(Paged {
        items,
        page: 1,
        page_size: total_items.max(1),
        total_items,
        total_pages: 1,
    })))
}
/// Adds an encrypted idempotent creator reply.
async fn reply(
    ctx: AppContext,
    headers: HeaderMap,
    ticket_id: String,
    body: SupportTicketMessageCreateRequest,
    expected_role: &str,
) -> Result<impl IntoResponse, StandardError> {
    let actor = actor(&ctx, &headers, expected_role).await?;
    let message = policy::reply(
        &ctx.db,
        &cipher(&ctx)?,
        policy::SupportTicketReplyInput {
            actor_id: &actor.id,
            actor_role: &actor.role,
            ticket_id: &ticket_id,
            body: &body.body,
            client_message_id: &body.client_message_id,
            parent_message_id: body.parent_message_id.as_deref(),
        },
    )
    .await?;
    Ok(Json(envelope(message)))
}
/// Reopens a resolved creator-owned ticket.
async fn reopen(
    ctx: AppContext,
    headers: HeaderMap,
    ticket_id: String,
    expected_role: &str,
) -> Result<impl IntoResponse, StandardError> {
    let actor = actor(&ctx, &headers, expected_role).await?;
    Ok(Json(envelope(
        policy::reopen(&ctx.db, &actor.id, &ticket_id).await?,
    )))
}
/// Validates that the JWT role matches the route namespace.
async fn actor(
    ctx: &AppContext,
    headers: &HeaderMap,
    expected_role: &str,
) -> Result<security::AuthenticatedUser, StandardError> {
    let actor = security::authenticated_user(ctx, headers).await?;
    if actor.role != expected_role {
        return Err(StandardError::Forbidden(format!(
            "{expected_role} role required"
        )));
    }
    Ok(actor)
}
/// Retrieves the server-only AES-GCM key initialized at process boot.
fn cipher(ctx: &AppContext) -> Result<TripMessageCipher, StandardError> {
    ctx.shared_store
        .get::<TripMessageCipher>()
        .ok_or_else(|| StandardError::InternalServerError("message cipher unavailable".into()))
}
/// Adds the unique request ID expected by all REST success envelopes.
fn envelope<T: Serialize>(data: T) -> ApiEnvelope<T> {
    ApiEnvelope {
        data,
        request_id: Uuid::new_v4().to_string(),
    }
}
