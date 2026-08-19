//! Driver presence state machine (contracts.md §8.3), heartbeat freshness, and
//! `DriverStatusDTO` assembly (§4.1). Drivers may request `online_idle`,
//! `offline`, or `on_break` only; every other presence transition is
//! system-driven (dispatch offer, trip stage, admin force-offline). Break
//! start/end is validated against active `break_policies` rows, never free
//! values (§2.15); break end returns the driver to the back of the queue.

use chrono::Utc;
use loco_rs::app::AppContext;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, PaginatorTrait, QueryFilter,
    QueryOrder, Set, TransactionTrait,
};
use serde::Serialize;
use uuid::Uuid;

use crate::{
    controllers::error::StandardError,
    domain::driver_dispatch_eligibility_policy::{
        current_subscription_state, exemptions_for, subscription_is_eligible, subscriptions_for,
    },
    domain::driver_kyc_lifecycle_policy as kyc,
    models::_entities::{break_policies, driver_break_logs, driver_queue_markers, drivers},
};

const VALID_BREAK_KINDS: [&str; 4] = ["prayer", "fuel", "lunch", "personal"];

#[derive(Debug, Clone, Serialize)]
pub(crate) struct DriverStatusDto {
    pub driver_id: String,
    pub driver_state: String,
    pub kyc_state: String,
    pub subscription_state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_h3_cell_8: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub queue_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heartbeat_at: Option<String>,
    pub break_state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub break_kind: Option<String>,
}

pub(crate) fn queue_key_for(driver: &drivers::Model) -> Option<String> {
    driver
        .active_h3_cell_8
        .as_ref()
        .map(|cell| format!("{cell}:{}:{}", driver.gender, driver.vehicle_type_id))
}

pub(crate) async fn status_for_driver(
    ctx: &AppContext,
    driver: &drivers::Model,
) -> Result<DriverStatusDto, StandardError> {
    let subscription_state = current_subscription_state(&ctx.db, driver).await?;
    Ok(DriverStatusDto {
        driver_id: driver.id.clone(),
        driver_state: driver.driver_state.clone(),
        kyc_state: driver.kyc_state.clone(),
        subscription_state,
        active_h3_cell_8: driver.active_h3_cell_8.clone(),
        queue_key: queue_key_for(driver),
        heartbeat_at: driver.heartbeat_at.clone(),
        break_state: driver.break_state.clone(),
        break_kind: driver.break_kind.clone(),
    })
}

/// Apply a driver-requested presence transition (§8.3). Returns the updated
/// driver row; the caller renders `DriverStatusDto` and/or broadcasts.
pub(crate) async fn update_status(
    ctx: &AppContext,
    driver: drivers::Model,
    status: &str,
    break_kind: Option<&str>,
    note: Option<&str>,
) -> Result<drivers::Model, StandardError> {
    match status {
        "online_idle" => match driver.driver_state.as_str() {
            "online_idle" => Ok(driver),
            "offline" => go_online(ctx, driver).await,
            "on_break" => end_break(ctx, driver).await,
            _ => Err(StandardError::Conflict("ERR_TRIP_INVALID_STATE".into())),
        },
        "offline" => match driver.driver_state.as_str() {
            "offline" => Ok(driver),
            "online_idle" => go_offline(ctx, driver).await,
            _ => Err(StandardError::Conflict("ERR_TRIP_INVALID_STATE".into())),
        },
        "on_break" => match driver.driver_state.as_str() {
            "online_idle" => start_break(ctx, driver, break_kind, note).await,
            "on_break" => Ok(driver),
            _ => Err(StandardError::Conflict("ERR_TRIP_INVALID_STATE".into())),
        },
        _ => Err(StandardError::BadRequest("invalid status value".into())),
    }
}

/// Server-authoritative heartbeat (§11): freshness uses server time only, so
/// the device `heartbeat_at` payload field is acknowledged but not stored.
pub(crate) async fn record_heartbeat(ctx: &AppContext, user_id: &str) -> Result<(), StandardError> {
    let driver = driver_by_user(&ctx.db, user_id).await?;
    let now = Utc::now().to_rfc3339();
    let mut active = driver.into_active_model();
    active.heartbeat_at = Set(Some(now.clone()));
    active.updated_at = Set(now);
    active.update(&ctx.db).await.map_err(database_error)?;
    Ok(())
}

async fn go_online(
    ctx: &AppContext,
    driver: drivers::Model,
) -> Result<drivers::Model, StandardError> {
    if driver.is_suspended {
        return Err(StandardError::ForbiddenCode("ERR_ACCOUNT_SUSPENDED".into()));
    }
    if driver.kyc_state != "approved" {
        return Err(StandardError::ForbiddenCode(
            "ERR_DRIVER_NOT_APPROVED".into(),
        ));
    }
    let now = Utc::now();
    let eligible = subscription_is_eligible(
        &driver,
        &subscriptions_for(&ctx.db, &driver.id).await?,
        &exemptions_for(&ctx.db, &driver.id).await?,
        now.naive_utc(),
    );
    if !eligible {
        return Err(StandardError::ForbiddenCode(
            "ERR_SUBSCRIPTION_EXPIRED".into(),
        ));
    }
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let now_rfc = now.to_rfc3339();
    let mut active = driver.clone().into_active_model();
    active.driver_state = Set("online_idle".into());
    // The queue entry stamp waits for a location fix when the driver has no
    // cell yet (dispatch requires both a cell and `queue_joined_at`).
    if driver.active_h3_cell_8.is_some() {
        active.queue_joined_at = Set(Some(now_rfc.clone()));
    }
    active.updated_at = Set(now_rfc);
    let updated = active.update(&tx).await.map_err(database_error)?;
    kyc::audit(
        &tx,
        &driver.user_id,
        "driver_presence_online",
        serde_json::json!({"driver_id": driver.id}),
    )
    .await?;
    tx.commit().await.map_err(database_error)?;
    Ok(updated)
}

async fn go_offline(
    ctx: &AppContext,
    driver: drivers::Model,
) -> Result<drivers::Model, StandardError> {
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let now_rfc = Utc::now().to_rfc3339();
    let mut active = driver.clone().into_active_model();
    active.driver_state = Set("offline".into());
    active.queue_joined_at = Set(None);
    active.updated_at = Set(now_rfc);
    let updated = active.update(&tx).await.map_err(database_error)?;
    kyc::audit(
        &tx,
        &driver.user_id,
        "driver_presence_offline",
        serde_json::json!({"driver_id": driver.id}),
    )
    .await?;
    tx.commit().await.map_err(database_error)?;
    Ok(updated)
}

async fn start_break(
    ctx: &AppContext,
    driver: drivers::Model,
    break_kind: Option<&str>,
    note: Option<&str>,
) -> Result<drivers::Model, StandardError> {
    let break_kind = kyc::required(break_kind.unwrap_or_default(), "break_kind")?;
    if !VALID_BREAK_KINDS.contains(&break_kind.as_str()) {
        return Err(StandardError::BadRequest("invalid break_kind".into()));
    }
    let policy = break_policies::Entity::find()
        .filter(break_policies::Column::BreakKind.eq(&break_kind))
        .filter(break_policies::Column::Status.eq("active"))
        .one(&ctx.db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::BadRequest("no active break policy for kind".into()))?;
    let day_start = Utc::now().format("%Y-%m-%dT00:00:00").to_string();
    let today_count = driver_break_logs::Entity::find()
        .filter(driver_break_logs::Column::DriverId.eq(&driver.id))
        .filter(driver_break_logs::Column::BreakKind.eq(&break_kind))
        .filter(driver_break_logs::Column::StartedAt.gte(day_start))
        .count(&ctx.db)
        .await
        .map_err(database_error)?;
    if today_count as i32 >= policy.max_daily_count {
        return Err(StandardError::BadRequest(
            "daily break limit reached for kind".into(),
        ));
    }

    let tx = ctx.db.begin().await.map_err(database_error)?;
    let now_rfc = Utc::now().to_rfc3339();
    let queue_key = queue_key_for(&driver);
    driver_break_logs::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        driver_id: Set(driver.id.clone()),
        break_kind: Set(break_kind.clone()),
        started_at: Set(now_rfc.clone()),
        ended_at: Set(None),
        source: Set("driver".into()),
        outcome: Set("open".into()),
        queue_key_before: Set(queue_key.clone()),
        queue_key_after: Set(None),
        created_by_user_id: Set(Some(driver.user_id.clone())),
        note: Set(note.unwrap_or_default().to_string()),
        created_at: Set(now_rfc.clone()),
    }
    .insert(&tx)
    .await
    .map_err(database_error)?;
    let mut active = driver.clone().into_active_model();
    active.driver_state = Set("on_break".into());
    active.break_state = Set("active".into());
    active.break_kind = Set(Some(break_kind));
    active.updated_at = Set(now_rfc);
    let updated = active.update(&tx).await.map_err(database_error)?;
    kyc::audit(
        &tx,
        &driver.user_id,
        "driver_break_started",
        serde_json::json!({"driver_id": driver.id}),
    )
    .await?;
    tx.commit().await.map_err(database_error)?;
    Ok(updated)
}

async fn end_break(
    ctx: &AppContext,
    driver: drivers::Model,
) -> Result<drivers::Model, StandardError> {
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let now_rfc = Utc::now().to_rfc3339();
    if let Some(open_log) = driver_break_logs::Entity::find()
        .filter(driver_break_logs::Column::DriverId.eq(&driver.id))
        .filter(driver_break_logs::Column::EndedAt.is_null())
        .order_by_desc(driver_break_logs::Column::StartedAt)
        .one(&tx)
        .await
        .map_err(database_error)?
    {
        let mut closed_log = open_log.into_active_model();
        closed_log.ended_at = Set(Some(now_rfc.clone()));
        closed_log.outcome = Set("completed".into());
        closed_log.queue_key_after = Set(queue_key_for(&driver));
        closed_log.update(&tx).await.map_err(database_error)?;
    }
    let mut active = driver.clone().into_active_model();
    active.driver_state = Set("online_idle".into());
    active.break_state = Set("none".into());
    active.break_kind = Set(None);
    // Break end re-enters the queue at the back with a fresh seniority stamp.
    active.queue_joined_at = Set(driver.active_h3_cell_8.is_some().then(|| now_rfc.clone()));
    active.updated_at = Set(now_rfc.clone());
    let updated = active.update(&tx).await.map_err(database_error)?;
    driver_queue_markers::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        driver_id: Set(driver.id.clone()),
        old_queue_key: Set(queue_key_for(&driver)),
        new_queue_key: Set(queue_key_for(&driver).unwrap_or_else(|| String::from("none"))),
        active_h3_cell_8: Set(driver.active_h3_cell_8.clone().unwrap_or_default()),
        queue_joined_at: Set(now_rfc.clone()),
        last_cell_changed_at: Set(now_rfc.clone()),
        reason: Set("break_end".into()),
        source: Set("driver_status".into()),
        created_at: Set(now_rfc),
    }
    .insert(&tx)
    .await
    .map_err(database_error)?;
    kyc::audit(
        &tx,
        &driver.user_id,
        "driver_break_ended",
        serde_json::json!({"driver_id": driver.id}),
    )
    .await?;
    tx.commit().await.map_err(database_error)?;
    Ok(updated)
}

pub(crate) async fn driver_by_user(
    db: &sea_orm::DatabaseConnection,
    user_id: &str,
) -> Result<drivers::Model, StandardError> {
    drivers::Entity::find()
        .filter(drivers::Column::UserId.eq(user_id))
        .one(db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("driver profile not found".into()))
}

fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("driver presence database failure: {error}"))
}
