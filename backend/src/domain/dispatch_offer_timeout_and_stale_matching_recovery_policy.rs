//! Durable dispatch timeout and stale-matching recovery (contracts.md
//! §8.2–§8.3, §11). Expired offers restore drivers to the back of the queue;
//! old matching trips are retried when the original dispatch pass failed.

use chrono::{Duration, Utc};
use loco_rs::app::AppContext;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, Set, TransactionTrait,
};
use uuid::Uuid;

use crate::{
    controllers::error::StandardError,
    domain::{
        dispatch_matching_and_offer_timeout_policy::{attempt_dispatch, DispatchAttemptOutcome},
        driver_dispatch_eligibility_policy::parse_server_time,
    },
    models::_entities::{dispatch_offers, driver_queue_markers, drivers, trips},
};

const STALE_MATCHING_GRACE_SECONDS: i64 = 10;

/// Mark every elapsed pending offer as expired, restore its driver to
/// `online_idle`, and continue matching each affected trip.
pub(crate) async fn timeout_expired_offers(
    ctx: &AppContext,
) -> Result<Vec<DispatchAttemptOutcome>, StandardError> {
    let now = Utc::now();
    let now_naive = now.naive_utc();
    let now_rfc = now.to_rfc3339();
    let expired = dispatch_offers::Entity::find()
        .filter(dispatch_offers::Column::Status.eq("pending"))
        .all(&ctx.db)
        .await
        .map_err(database_error)?
        .into_iter()
        .filter(|offer| {
            parse_server_time(&offer.expires_at).is_some_and(|expires| expires <= now_naive)
        })
        .collect::<Vec<_>>();
    if expired.is_empty() {
        return Ok(Vec::new());
    }

    let tx = ctx.db.begin().await.map_err(database_error)?;
    let mut affected_trips = Vec::new();
    for offer in &expired {
        let mut stale = offer.clone().into_active_model();
        stale.status = Set("expired".into());
        stale.timeout_at = Set(Some(now_rfc.clone()));
        stale.update(&tx).await.map_err(database_error)?;
        if let Some(driver) = drivers::Entity::find_by_id(&offer.driver_id)
            .one(&tx)
            .await
            .map_err(database_error)?
        {
            if driver.driver_state == "dispatch_pending" {
                let mut idle_driver = driver.clone().into_active_model();
                idle_driver.driver_state = Set("online_idle".into());
                idle_driver.queue_joined_at = Set(Some(now_rfc.clone()));
                idle_driver.updated_at = Set(now_rfc.clone());
                idle_driver.update(&tx).await.map_err(database_error)?;
                driver_queue_markers::ActiveModel {
                    id: Set(Uuid::new_v4().to_string()),
                    driver_id: Set(driver.id.clone()),
                    old_queue_key: Set(Some(offer.queue_key.clone())),
                    new_queue_key: Set(offer.queue_key.clone()),
                    active_h3_cell_8: Set(driver.active_h3_cell_8.clone().unwrap_or_default()),
                    queue_joined_at: Set(now_rfc.clone()),
                    last_cell_changed_at: Set(now_rfc.clone()),
                    reason: Set("driver_timeout".into()),
                    source: Set("dispatch_timeout".into()),
                    created_at: Set(now_rfc.clone()),
                }
                .insert(&tx)
                .await
                .map_err(database_error)?;
            }
        }
        affected_trips.push(offer.trip_id.clone());
    }
    tx.commit().await.map_err(database_error)?;

    let mut outcomes = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for trip_id in affected_trips {
        if seen.insert(trip_id.clone()) {
            match attempt_dispatch(ctx, &trip_id).await? {
                DispatchAttemptOutcome::Noop => {}
                outcome => outcomes.push(outcome),
            }
        }
    }
    Ok(outcomes)
}

/// Recover matching trips that have no pending offer and are older than the
/// grace window, allowing the continuation worker to re-arm dispatch.
pub(crate) async fn recover_stale_matching_trips(
    ctx: &AppContext,
) -> Result<Vec<DispatchAttemptOutcome>, StandardError> {
    let cutoff = (Utc::now() - Duration::seconds(STALE_MATCHING_GRACE_SECONDS)).to_rfc3339();
    let candidates = trips::Entity::find()
        .filter(trips::Column::TripState.eq("matching"))
        .filter(trips::Column::CreatedAt.lte(cutoff))
        .all(&ctx.db)
        .await
        .map_err(database_error)?;
    let mut outcomes = Vec::new();
    for trip in candidates {
        let pending = dispatch_offers::Entity::find()
            .filter(dispatch_offers::Column::TripId.eq(&trip.id))
            .filter(dispatch_offers::Column::Status.eq("pending"))
            .one(&ctx.db)
            .await
            .map_err(database_error)?
            .is_some();
        if pending {
            continue;
        }
        match attempt_dispatch(ctx, &trip.id).await? {
            DispatchAttemptOutcome::Noop => {}
            outcome => outcomes.push(outcome),
        }
    }
    Ok(outcomes)
}

fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("dispatch timeout database failure: {error}"))
}
