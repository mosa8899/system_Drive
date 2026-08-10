use std::{collections::HashSet, time::Instant};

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
use loco_rs::app::{AppContext, Initializer};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use uuid::Uuid;

const WS_NON_LOCATION_RATE_LIMIT_PER_MINUTE: f64 = 60.0;
const WS_NON_LOCATION_BURST: f64 = 90.0;

use crate::{
    controllers::{
        auth::authentication_security_and_password_recovery as security, error::StandardError,
    },
    domain::trip_conversation_service::{
        self as conversation, TripConversationReadResponse, TripMessageCreateRequest,
        TripMessageDto, TripMessageSendOutcome,
    },
    domain::trip_message_aes_gcm_encryption::TripMessageCipher,
};

#[derive(Clone, Debug, Serialize)]
pub struct WsEventEnvelope<T> {
    #[serde(rename = "type")]
    event_type: String,
    event_id: String,
    sent_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    correlation_id: Option<String>,
    trip_id: String,
    payload: T,
}

#[derive(Clone, Debug, Serialize)]
struct TripMessageCreatedEvent {
    message: TripMessageDto,
}

#[derive(Clone, Debug)]
struct TripBroadcast {
    recipients: HashSet<String>,
    encoded_event: String,
}

#[derive(Clone)]
pub struct TripEventHub {
    sender: broadcast::Sender<TripBroadcast>,
}

impl TripEventHub {
    fn new() -> Self {
        let (sender, _) = broadcast::channel(128);
        Self { sender }
    }
    fn subscribe(&self) -> broadcast::Receiver<TripBroadcast> {
        self.sender.subscribe()
    }
    fn publish(&self, recipients: HashSet<String>, message: TripMessageDto) {
        let event = WsEventEnvelope {
            event_type: "trip.message_created".into(),
            event_id: Uuid::new_v4().to_string(),
            sent_at: chrono::Utc::now().to_rfc3339(),
            correlation_id: None,
            trip_id: message.trip_id.clone(),
            payload: TripMessageCreatedEvent { message },
        };
        if let Ok(encoded_event) = serde_json::to_string(&event) {
            let _ = self.sender.send(TripBroadcast {
                recipients,
                encoded_event,
            });
        }
    }
}

pub struct TripEventHubInitializer;
#[async_trait::async_trait]
impl Initializer for TripEventHubInitializer {
    fn name(&self) -> String {
        "trip-conversation-event-hub".into()
    }
    async fn before_run(&self, ctx: &AppContext) -> loco_rs::Result<()> {
        let cipher = TripMessageCipher::from_environment()
            .map_err(|error| loco_rs::Error::Message(error.to_string()))?;
        ctx.shared_store.insert(cipher);
        ctx.shared_store.insert(TripEventHub::new());
        Ok(())
    }
}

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

struct WsNonLocationRateLimiter {
    tokens: f64,
    last_refill: Instant,
}

impl WsNonLocationRateLimiter {
    fn new() -> Self {
        Self {
            tokens: WS_NON_LOCATION_BURST,
            last_refill: Instant::now(),
        }
    }

    fn allows_event(&mut self) -> bool {
        let now = Instant::now();
        let elapsed_minutes = now.duration_since(self.last_refill).as_secs_f64() / 60.0;
        self.tokens = (self.tokens + elapsed_minutes * WS_NON_LOCATION_RATE_LIMIT_PER_MINUTE)
            .min(WS_NON_LOCATION_BURST);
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
    let mut rate_limiter = WsNonLocationRateLimiter::new();
    loop {
        tokio::select! {
            incoming = socket.next() => match incoming {
                Some(Ok(Message::Text(text))) => {
                    if !rate_limiter.allows_event() {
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
    if incoming.event_type != "trip.message_send"
        || incoming.event_id.trim().is_empty()
        || incoming.sent_at.trim().is_empty()
    {
        return Err(StandardError::WebSocketInvalidPayload);
    }
    let event: TripMessageSendEvent = serde_json::from_value(incoming.payload)
        .map_err(|_| StandardError::WebSocketInvalidPayload)?;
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
    hub.publish(outcome.recipients.clone(), outcome.message.clone());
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
