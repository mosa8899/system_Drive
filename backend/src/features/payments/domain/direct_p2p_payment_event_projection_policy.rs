//! Post-commit payment event projection for Direct P2P handshake changes.
//!
//! Events contain only the contract-visible payment fields. Controllers and
//! workers publish the returned descriptor after their transaction commits.

use crate::{
    domain::dispatch_matching_and_offer_timeout_policy::DispatchEvent,
    models::_entities::{payments, trips},
};

/// Project the event matching a committed answer transition.
pub(crate) fn for_answer(
    trip: &trips::Model,
    driver_user_id: String,
    payment: &payments::Model,
    dispute_id: Option<String>,
    opened_at: String,
) -> DispatchEvent {
    let recipients = [trip.customer_id.clone(), driver_user_id]
        .into_iter()
        .collect();
    match payment.payment_state.as_str() {
        "pending_driver_confirmation" => DispatchEvent {
            recipients,
            event_type: "payment.awaiting_driver_confirmation",
            trip_id: trip.id.clone(),
            driver_id: trip.driver_id.clone(),
            payload: serde_json::json!({
                "trip_id": trip.id,
                "settlement_method": trip.settlement_method,
                "quoted_total_fare": trip.quoted_total_fare,
                "quoted_currency": trip.quoted_currency,
                "answered_at": payment.customer_answer_at,
            }),
        },
        "confirmed" => DispatchEvent {
            recipients,
            event_type: "payment.confirmed",
            trip_id: trip.id.clone(),
            driver_id: trip.driver_id.clone(),
            payload: serde_json::json!({
                "trip_id": trip.id,
                "confirmed_at": payment.driver_answer_at,
            }),
        },
        "disputed" | "conflict_disputed" => {
            disputed(trip, recipients, payment, dispute_id, opened_at)
        }
        _ => unreachable!("validated payment transition produced an unknown state"),
    }
}

/// Project a committed payment dispute event for any dispute source.
pub(crate) fn disputed(
    trip: &trips::Model,
    recipients: Vec<String>,
    payment: &payments::Model,
    dispute_id: Option<String>,
    opened_at: String,
) -> DispatchEvent {
    DispatchEvent {
        recipients,
        event_type: "payment.disputed",
        trip_id: trip.id.clone(),
        driver_id: trip.driver_id.clone(),
        payload: serde_json::json!({
            "trip_id": trip.id,
            "dispute_ticket_id": dispute_id.or(payment.dispute_ticket_id.clone()),
            "payment_state": payment.payment_state,
            "opened_at": opened_at,
        }),
    }
}
