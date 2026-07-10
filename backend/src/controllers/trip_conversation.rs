use std::collections::HashSet;

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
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

use crate::{
    controllers::{
        auth::authentication_security_and_password_recovery as security, error::StandardError,
    },
    domain::trip_conversation_service::{
        self as conversation, TripConversationReadResponse, TripMessageCreateRequest,
        TripMessageDto,
    },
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
    payload: serde_json::Value,
}
#[derive(Debug, Deserialize)]
struct TripMessageSendEvent {
    trip_id: String,
    client_message_id: String,
    body: String,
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
    let data = conversation::read_or_create(&ctx.db, &actor, trip_id).await?;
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
    let message = conversation::send(&ctx.db, &actor, trip_id, request).await?;
    publish_message(ctx, message.clone()).await?;
    Ok(Json(envelope(message)))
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
    loop {
        tokio::select! {
            incoming = socket.next() => match incoming {
                Some(Ok(Message::Text(text))) => {
                    match process_websocket_event(&ctx, &actor, &text).await {
                        Ok(()) => {},
                        Err(error) => { if socket.send(Message::Text(websocket_error(error).into())).await.is_err() { return; } }
                    }
                }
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
    if incoming.event_type != "trip.message_send" {
        return Err(StandardError::WebSocketInvalidPayload);
    }
    let event: TripMessageSendEvent = serde_json::from_value(incoming.payload)
        .map_err(|_| StandardError::WebSocketInvalidPayload)?;
    let message = conversation::send(
        &ctx.db,
        actor,
        &event.trip_id,
        TripMessageCreateRequest {
            body: event.body,
            client_message_id: event.client_message_id,
            parent_message_id: None,
        },
    )
    .await?;
    publish_message(ctx, message).await
}

async fn publish_message(ctx: &AppContext, message: TripMessageDto) -> Result<(), StandardError> {
    let recipients = conversation::participant_user_ids(&ctx.db, &message.trip_id).await?;
    let hub = ctx.shared_store.get::<TripEventHub>().ok_or_else(|| {
        StandardError::InternalServerError("trip event hub is unavailable".into())
    })?;
    hub.publish(recipients, message);
    Ok(())
}

fn enforce_route_role(actual: &str, expected: &str) -> Result<(), StandardError> {
    if actual == expected {
        Ok(())
    } else {
        Err(StandardError::Forbidden(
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
fn websocket_error(error: StandardError) -> String {
    serde_json::json!({"type":"error","event_id":Uuid::new_v4().to_string(),"sent_at":chrono::Utc::now().to_rfc3339(),"payload":{"code":error.to_string()}}).to_string()
}
