use std::time::Instant;
use tokio::time::Duration;

use axum::{
    extract::{
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
        Path, Query, State,
    },
    http::HeaderMap,
    response::{IntoResponse, Response},
    Json,
};
use futures_util::StreamExt;
use loco_rs::app::AppContext;
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use uuid::Uuid;

const WS_NON_LOCATION_RATE_LIMIT_PER_MINUTE: f64 = 60.0;
const WS_NON_LOCATION_BURST: f64 = 90.0;
const DRIVER_LOCATION_RATE_LIMIT_PER_MINUTE: f64 = 30.0;
const DRIVER_LOCATION_BURST: f64 = 90.0;

use crate::{
    controllers::{
        auth::authentication_security_and_password_recovery as security,
        driver_presence_status_and_location as presence_surface, error::StandardError,
    },
    domain::{
        driver_location_and_h3_cell_movement_policy::LocationSample,
        trip_cancellation_policy as cancellation,
        trip_conversation_service::{
            self as conversation, TripConversationReadResponse, TripMessageCreateRequest,
            TripMessageDto, TripMessageSendOutcome,
        },
        trip_message_aes_gcm_encryption::TripMessageCipher,
    },
    ws::{publish_dispatch_event, TripEventHub},
};

#[derive(Debug, Serialize)]
struct ApiEnvelope<T> {
    data: T,
    request_id: String,
}
#[derive(Debug, Deserialize)]
pub struct WsQuery {
    protocol_version: u8,
}
#[derive(Debug, Deserialize)]
struct IncomingEnvelope {
    #[serde(rename = "type")]
    event_type: String,
    event_id: String,
    sent_at: String,
    payload: serde_json::Value,
}
#[derive(Debug, Deserialize)]
struct TripMessageSendEvent {
    trip_id: String,
    client_message_id: String,
    body: String,
}
#[derive(Debug, Deserialize)]
struct TripCancelEvent {
    trip_id: String,
    reason_code: String,
    #[serde(default)]
    #[allow(dead_code)]
    note: Option<String>,
}
#[derive(Debug, Deserialize)]
struct DriverHeartbeatEvent {
    heartbeat_at: String,
}
#[derive(Debug, Deserialize)]
struct DriverStatusEvent {
    status: String,
    #[serde(default)]
    break_kind: Option<String>,
}

struct TokenBucketRateLimiter {
    tokens: f64,
    refill_per_minute: f64,
    burst: f64,
    last_refill: Instant,
}

impl TokenBucketRateLimiter {
    fn non_location() -> Self {
        Self {
            tokens: WS_NON_LOCATION_BURST,
            refill_per_minute: WS_NON_LOCATION_RATE_LIMIT_PER_MINUTE,
            burst: WS_NON_LOCATION_BURST,
            last_refill: Instant::now(),
        }
    }
    fn driver_location() -> Self {
        Self {
            tokens: DRIVER_LOCATION_BURST,
            refill_per_minute: DRIVER_LOCATION_RATE_LIMIT_PER_MINUTE,
            burst: DRIVER_LOCATION_BURST,
            last_refill: Instant::now(),
        }
    }

    fn allows_event(&mut self) -> bool {
        let now = Instant::now();
        let elapsed_minutes = now.duration_since(self.last_refill).as_secs_f64() / 60.0;
        self.tokens = (self.tokens + elapsed_minutes * self.refill_per_minute).min(self.burst);
        self.last_refill = now;
        if self.tokens < 1.0 {
            return false;
        }
        self.tokens -= 1.0;
        true
    }
}

pub async fn customer_get(
    Path(trip_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    read_for_role(&ctx, &headers, &trip_id, "customer").await
}
pub async fn driver_get(
    Path(trip_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    read_for_role(&ctx, &headers, &trip_id, "driver").await
}
pub async fn customer_send(
    Path(trip_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(request): Json<TripMessageCreateRequest>,
) -> Result<impl IntoResponse, StandardError> {
    send_for_role(&ctx, &headers, &trip_id, "customer", request).await
}
pub async fn driver_send(
    Path(trip_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(request): Json<TripMessageCreateRequest>,
) -> Result<impl IntoResponse, StandardError> {
    send_for_role(&ctx, &headers, &trip_id, "driver", request).await
}

async fn read_for_role(
    ctx: &AppContext,
    headers: &HeaderMap,
    trip_id: &str,
    role: &str,
) -> Result<Json<ApiEnvelope<TripConversationReadResponse>>, StandardError> {
    let actor = security::authenticated_user(ctx, headers).await?;
    enforce_route_role(&actor.role, role)?;
    let data =
        conversation::read_or_create(&ctx.db, &message_cipher(ctx)?, &actor, trip_id).await?;
    Ok(Json(envelope(data)))
}

async fn send_for_role(
    ctx: &AppContext,
    headers: &HeaderMap,
    trip_id: &str,
    role: &str,
    request: TripMessageCreateRequest,
) -> Result<Json<ApiEnvelope<TripMessageDto>>, StandardError> {
    let actor = security::authenticated_user(ctx, headers).await?;
    enforce_route_role(&actor.role, role)?;
    let outcome =
        conversation::send(&ctx.db, &message_cipher(ctx)?, &actor, trip_id, request).await?;
    publish_message(ctx, &outcome)?;
    Ok(Json(envelope(outcome.message)))
}

pub async fn websocket(
    Query(query): Query<WsQuery>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Result<Response, StandardError> {
    if query.protocol_version != 1 {
        return Err(StandardError::WebSocketInvalidPayload);
    }
    let actor = security::authenticated_user(&ctx, &headers).await?;
    Ok(upgrade.on_upgrade(move |socket| websocket_session(socket, ctx, actor)))
}

async fn websocket_session(
    mut socket: WebSocket,
    ctx: AppContext,
    actor: security::AuthenticatedUser,
) {
    let Some(hub) = ctx.shared_store.get::<TripEventHub>() else {
        return;
    };
    let mut broadcasts = hub.subscribe();
    let mut rate_limiter = TokenBucketRateLimiter::non_location();
    let mut location_limiter = TokenBucketRateLimiter::driver_location();
    let mut session_check = tokio::time::interval(Duration::from_secs(5));
    loop {
        tokio::select! {
            _ = session_check.tick() => {
                if !security::session_is_active(&ctx, &actor).await {
                    let _ = socket.send(Message::Close(Some(CloseFrame { code: 4003_u16, reason: "session revoked".into() }))).await;
                    return;
                }
            },
            incoming = socket.next() => match incoming {
                Some(Ok(Message::Text(text))) => {
                    let is_location = incoming_type_is_location(&text);
                    let bucket_ok = if is_location {
                        location_limiter.allows_event()
                    } else {
                        rate_limiter.allows_event()
                    };
                    if !bucket_ok {
                        let _ = socket.send(Message::Close(Some(CloseFrame { code: 4004_u16, reason: "rate limit exceeded".into() }))).await;
                        return;
                    }
                    match process_websocket_event(&ctx, &actor, &text).await {
                        Ok(()) => {},
                        Err(error) => { if socket.send(Message::Text(websocket_error(error).into())).await.is_err() { return; } }
                    }
                }
                Some(Ok(Message::Ping(_))) | Some(Ok(Message::Pong(_))) => {},
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return,
                _ => { if socket.send(Message::Text(websocket_error(StandardError::WebSocketInvalidPayload).into())).await.is_err() { return; } }
            },
            broadcast = broadcasts.recv() => match broadcast {
                Ok(event) if event.recipients.contains(&actor.id) => { if socket.send(Message::Text(event.encoded_event.into())).await.is_err() { return; } },
                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {},
                Err(broadcast::error::RecvError::Closed) => return,
            }
        }
    }
}

async fn process_websocket_event(
    ctx: &AppContext,
    actor: &security::AuthenticatedUser,
    text: &str,
) -> Result<(), StandardError> {
    let incoming: IncomingEnvelope =
        serde_json::from_str(text).map_err(|_| StandardError::WebSocketInvalidPayload)?;
    if incoming.event_id.trim().is_empty() || incoming.sent_at.trim().is_empty() {
        return Err(StandardError::WebSocketInvalidPayload);
    }
    match incoming.event_type.as_str() {
        "trip.message_send" => handle_trip_message_send(ctx, actor, incoming.payload).await,
        "driver.location" => handle_driver_location(ctx, actor, incoming.payload).await,
        "driver.heartbeat" => handle_driver_heartbeat(ctx, actor, incoming.payload).await,
        "driver.status" => handle_driver_status(ctx, actor, incoming.payload).await,
        "trip.cancel" => handle_trip_cancel(ctx, actor, incoming.payload).await,
        _ => Err(StandardError::WebSocketInvalidPayload),
    }
}

fn incoming_type_is_location(text: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|value| value["type"].as_str().map(str::to_owned))
        .is_some_and(|event_type| event_type == "driver.location")
}

async fn handle_trip_message_send(
    ctx: &AppContext,
    actor: &security::AuthenticatedUser,
    payload: serde_json::Value,
) -> Result<(), StandardError> {
    let event: TripMessageSendEvent =
        serde_json::from_value(payload).map_err(|_| StandardError::WebSocketInvalidPayload)?;
    let outcome = conversation::send(
        &ctx.db,
        &message_cipher(ctx)?,
        actor,
        &event.trip_id,
        TripMessageCreateRequest {
            body: event.body,
            client_message_id: event.client_message_id,
            parent_message_id: None,
        },
    )
    .await?;
    publish_message(ctx, &outcome)
}

async fn handle_driver_location(
    ctx: &AppContext,
    actor: &security::AuthenticatedUser,
    payload: serde_json::Value,
) -> Result<(), StandardError> {
    if actor.role != "driver" {
        return Err(StandardError::Forbidden("driver role required".into()));
    }
    let sample: LocationSample =
        serde_json::from_value(payload).map_err(|_| StandardError::WebSocketInvalidPayload)?;
    let driver = crate::domain::driver_presence_status_and_heartbeat_policy::driver_by_user(
        &ctx.db, &actor.id,
    )
    .await?;
    presence_surface::ingest_from_websocket(ctx, &driver, sample).await
}

async fn handle_driver_heartbeat(
    ctx: &AppContext,
    actor: &security::AuthenticatedUser,
    payload: serde_json::Value,
) -> Result<(), StandardError> {
    if actor.role != "driver" {
        return Err(StandardError::Forbidden("driver role required".into()));
    }
    let event: DriverHeartbeatEvent =
        serde_json::from_value(payload).map_err(|_| StandardError::WebSocketInvalidPayload)?;
    if event.heartbeat_at.trim().is_empty() {
        return Err(StandardError::WebSocketInvalidPayload);
    }
    presence_surface::heartbeat_from_websocket(ctx, &actor.id).await
}

async fn handle_driver_status(
    ctx: &AppContext,
    actor: &security::AuthenticatedUser,
    payload: serde_json::Value,
) -> Result<(), StandardError> {
    if actor.role != "driver" {
        return Err(StandardError::Forbidden("driver role required".into()));
    }
    let event: DriverStatusEvent =
        serde_json::from_value(payload).map_err(|_| StandardError::WebSocketInvalidPayload)?;
    let driver = crate::domain::driver_presence_status_and_heartbeat_policy::driver_by_user(
        &ctx.db, &actor.id,
    )
    .await?;
    presence_surface::status_from_websocket(ctx, driver, &event.status, event.break_kind.as_deref())
        .await
}

async fn handle_trip_cancel(
    ctx: &AppContext,
    actor: &security::AuthenticatedUser,
    payload: serde_json::Value,
) -> Result<(), StandardError> {
    let event: TripCancelEvent =
        serde_json::from_value(payload).map_err(|_| StandardError::WebSocketInvalidPayload)?;
    if event.reason_code.trim().is_empty() {
        return Err(StandardError::WebSocketInvalidPayload);
    }
    let role = if actor.role == "driver" {
        "driver"
    } else {
        "customer"
    };
    let outcome = cancellation::cancel_trip(
        ctx,
        &actor.id,
        role,
        &event.trip_id,
        Some(event.reason_code.as_str()),
    )
    .await?;
    for event in &outcome.events {
        publish_dispatch_event(ctx, event);
    }
    Ok(())
}

fn publish_message(
    ctx: &AppContext,
    outcome: &TripMessageSendOutcome,
) -> Result<(), StandardError> {
    if !outcome.inserted {
        return Ok(());
    }
    let hub = ctx.shared_store.get::<TripEventHub>().ok_or_else(|| {
        StandardError::InternalServerError("trip event hub is unavailable".into())
    })?;
    hub.publish_message(outcome.recipients.clone(), outcome.message.clone());
    Ok(())
}

fn enforce_route_role(actual: &str, expected: &str) -> Result<(), StandardError> {
    if actual == expected {
        Ok(())
    } else {
        Err(StandardError::ForbiddenCode(
            "ERR_CONVERSATION_FORBIDDEN".into(),
        ))
    }
}
fn envelope<T>(data: T) -> ApiEnvelope<T> {
    ApiEnvelope {
        data,
        request_id: Uuid::new_v4().to_string(),
    }
}
fn message_cipher(ctx: &AppContext) -> Result<TripMessageCipher, StandardError> {
    ctx.shared_store.get::<TripMessageCipher>().ok_or_else(|| {
        StandardError::InternalServerError("trip message cipher is unavailable".into())
    })
}

fn websocket_error(error: StandardError) -> String {
    let code = match error {
        StandardError::Conflict(code) | StandardError::ForbiddenCode(code) => code,
        StandardError::WebSocketInvalidPayload => "ERR_WS_INVALID_PAYLOAD".into(),
        _ => "ERR_WS_INVALID_PAYLOAD".into(),
    };
    serde_json::json!({"type":"error","event_id":Uuid::new_v4().to_string(),"sent_at":chrono::Utc::now().to_rfc3339(),"payload":{"code":code}}).to_string()
}
