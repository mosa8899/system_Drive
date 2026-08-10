use std::collections::{BTreeMap, HashMap};

use crate::models::_entities::{
    break_policies, dispatch_offers, dispute_tickets, panic_incidents, payments, support_tickets,
    trip_conversations, trip_messages, trips,
};

use super::h3_queue_projection::{QueueDriverProjection, QueueKey};

/// A complete read-only image of durable operational state at one server instant.
#[allow(dead_code)] // The projections are intentionally populated before their controller phases land.
#[derive(Clone, Debug, Default)]
pub(crate) struct RuntimeSnapshot {
    pub(crate) settings: HashMap<String, String>,
    pub(crate) break_policies: Vec<break_policies::Model>,
    pub(crate) active_drivers: HashMap<String, RuntimeDriverProjection>,
    pub(crate) open_trips: HashMap<String, trips::Model>,
    pub(crate) dispatch_offers: HashMap<String, dispatch_offers::Model>,
    pub(crate) h3_queues: BTreeMap<QueueKey, Vec<QueueDriverProjection>>,
    pub(crate) conversations: HashMap<String, trip_conversations::Model>,
    pub(crate) conversation_messages: HashMap<String, Vec<trip_messages::Model>>,
    pub(crate) payments: HashMap<String, payments::Model>,
    pub(crate) disputes: HashMap<String, dispute_tickets::Model>,
    pub(crate) active_panic_incidents: HashMap<String, panic_incidents::Model>,
    pub(crate) open_support_tickets: HashMap<String, support_tickets::Model>,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct RuntimeDriverProjection {
    pub(crate) id: String,
    pub(crate) user_id: String,
    pub(crate) driver_state: String,
    pub(crate) kyc_state: String,
    pub(crate) subscription_eligible: bool,
    pub(crate) active_h3_cell_8: Option<String>,
    pub(crate) heartbeat_at: Option<String>,
}
