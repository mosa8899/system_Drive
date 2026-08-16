//! Real-time event transport shared by the conversation controller and the
//! dispatch continuation worker. The hub is process-wide; WebSocket sessions
//! subscribe and receive only events whose `recipients` include their user id.

pub(crate) mod trip_event_hub;

pub(crate) use trip_event_hub::{publish_dispatch_event, TripEventHub};
