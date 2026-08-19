//! Process-wide trip event hub (docs/contracts.md §6.3). Conversations publish
//! `trip.message_created`; the dispatch pipeline publishes ride-request,
//! assignment, status, and cancellation events to authorized recipients.

use std::collections::HashSet;

use loco_rs::app::{AppContext, Initializer};
use serde::Serialize;
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::domain::{
    dispatch_matching_and_offer_timeout_policy::DispatchEvent,
    driver_location_and_h3_cell_movement_policy::DriverH3CellMovementTracker,
    trip_conversation_service::TripMessageDto, trip_message_aes_gcm_encryption::TripMessageCipher,
};

/// Best-effort dispatch of a domain-produced event through the shared hub.
/// Used by the trip/driver controllers and the dispatch continuation worker.
pub(crate) fn publish_dispatch_event(ctx: &AppContext, event: &DispatchEvent) {
    let Some(hub) = ctx.shared_store.get::<TripEventHub>() else {
        return;
    };
    let recipients: HashSet<String> = event.recipients.iter().cloned().collect();
    hub.publish_event(
        recipients,
        event.event_type,
        &event.trip_id,
        event.driver_id.clone(),
        &event.payload,
    );
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct WsEventEnvelope<T> {
    #[serde(rename = "type")]
    event_type: String,
    event_id: String,
    sent_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    correlation_id: Option<String>,
    trip_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    driver_id: Option<String>,
    payload: T,
}

#[derive(Clone, Debug)]
pub(crate) struct TripBroadcast {
    pub(crate) recipients: HashSet<String>,
    pub(crate) encoded_event: String,
}

#[derive(Clone)]
pub(crate) struct TripEventHub {
    sender: broadcast::Sender<TripBroadcast>,
}

impl TripEventHub {
    pub(crate) fn new() -> Self {
        let (sender, _) = broadcast::channel(128);
        Self { sender }
    }

    pub(crate) fn subscribe(&self) -> broadcast::Receiver<TripBroadcast> {
        self.sender.subscribe()
    }

    /// Publish a conversation message event to the trip's participants.
    pub(crate) fn publish_message(&self, recipients: HashSet<String>, message: TripMessageDto) {
        let trip_id = message.trip_id.clone();
        self.publish_event(
            recipients,
            "trip.message_created",
            &trip_id,
            None,
            &TripMessageCreatedEvent { message },
        );
    }

    /// Encode and broadcast a `type` envelope to the given user recipients.
    /// Delivery is best-effort: receivers that never subscribed (or fell
    /// behind) simply miss the event and reconcile on reconnect (§6.3).
    pub(crate) fn publish_event<T: Serialize>(
        &self,
        recipients: HashSet<String>,
        event_type: &str,
        trip_id: &str,
        driver_id: Option<String>,
        payload: &T,
    ) {
        let event = WsEventEnvelope {
            event_type: event_type.into(),
            event_id: Uuid::new_v4().to_string(),
            sent_at: chrono::Utc::now().to_rfc3339(),
            correlation_id: None,
            trip_id: trip_id.into(),
            driver_id,
            payload,
        };
        if let Ok(encoded_event) = serde_json::to_string(&event) {
            let _ = self.sender.send(TripBroadcast {
                recipients,
                encoded_event,
            });
        }
    }
}

#[derive(Clone, Debug, Serialize)]
struct TripMessageCreatedEvent {
    message: TripMessageDto,
}

pub(crate) struct TripEventHubInitializer;

#[async_trait::async_trait]
impl Initializer for TripEventHubInitializer {
    fn name(&self) -> String {
        "trip-event-hub".into()
    }

    async fn before_run(&self, ctx: &AppContext) -> loco_rs::Result<()> {
        let cipher = TripMessageCipher::from_environment()
            .map_err(|error| loco_rs::Error::Message(error.to_string()))?;
        ctx.shared_store.insert(cipher);
        ctx.shared_store.insert(TripEventHub::new());
        ctx.shared_store.insert(DriverH3CellMovementTracker::new());
        Ok(())
    }
}
