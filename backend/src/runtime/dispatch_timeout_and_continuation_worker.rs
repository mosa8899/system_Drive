//! In-process dispatch continuation worker (contracts.md §8.2).
//!
//! Polls every `dispatch_continuation_poll_seconds` for `pending` offers whose
//! `expires_at` has passed, expires them, restores each driver to `online_idle`
//! at the back of the queue, and continues matching the affected trip so it
//! never stays stuck in `matching`. Emitted events (next `dispatch.ride_request`
//! or `trip.cancelled`) are broadcast through the shared event hub.

use std::time::Duration;

use loco_rs::app::AppContext;
use tokio::time::sleep;

use crate::{
    domain::{
        direct_p2p_payment_handshake_timeout_policy as payment,
        dispatch_matching_and_offer_timeout_policy::DispatchAttemptOutcome,
        dispatch_offer_timeout_and_stale_matching_recovery_policy as dispatch,
    },
    runtime::RuntimeState,
    ws::publish_dispatch_event,
};

pub(crate) const DISPATCH_CONTINUATION_POLL_SECONDS: u64 = 5;

/// Spawn the continuation loop. Safe to call once per process; the loop waits
/// for the runtime projections to be ready and never crashes on DB errors.
pub(crate) fn spawn(ctx: AppContext) {
    tokio::spawn(async move {
        loop {
            sleep(Duration::from_secs(DISPATCH_CONTINUATION_POLL_SECONDS)).await;
            let Some(state) = ctx.shared_store.get::<RuntimeState>() else {
                continue;
            };
            if !state.is_ready() {
                continue;
            }
            let timeout_outcomes = match dispatch::timeout_expired_offers(&ctx).await {
                Ok(outcomes) => outcomes,
                Err(error) => {
                    tracing::warn!(error.msg = %error, "dispatch continuation tick failed");
                    continue;
                }
            };
            let stale_outcomes = match dispatch::recover_stale_matching_trips(&ctx).await {
                Ok(outcomes) => outcomes,
                Err(error) => {
                    tracing::warn!(error.msg = %error, "dispatch stale-matching sweep failed");
                    continue;
                }
            };
            for outcome in timeout_outcomes.into_iter().chain(stale_outcomes) {
                match outcome {
                    DispatchAttemptOutcome::OfferCreated { event, .. }
                    | DispatchAttemptOutcome::NoDriver { event, .. } => {
                        publish_dispatch_event(&ctx, &event);
                    }
                    DispatchAttemptOutcome::Noop => {}
                }
            }
            match payment::expire_stale_payment_handshakes(&ctx).await {
                Ok(events) => {
                    for event in events {
                        publish_dispatch_event(&ctx, &event);
                    }
                }
                Err(error) => {
                    tracing::warn!(error.msg = %error, "payment handshake timeout sweep failed");
                }
            }
        }
    });
}
