//! Driver subscription read surface and admin day-credit grants.
//!
//! `driver.getActiveSubscription` returns the durable subscription row as-is
//! when one exists; an active exemption without a subscription row renders the
//! derived `exempted` state (§4.2). Day credits require MANAGE_DRIVERS (8) and
//! follow the §17.3 atomic grant + audit rules.

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use loco_rs::app::AppContext;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    controllers::{
        auth::authentication_security_and_password_recovery as authorization,
        error::StandardError,
    },
    domain::{
        driver_kyc_lifecycle_policy as identity,
        driver_subscription_day_credits_and_activation_policy as credits,
    },
    models::_entities::{
        driver_subscription_exemptions, driver_subscriptions, subscription_day_credits,
    },
};

/// Admin permission bit pinned by `docs/contracts.md` §3.
const MANAGE_DRIVERS: i64 = 8;

/// Shared success envelope; `request_id` correlates server-side audit traces.
#[derive(Serialize)]
pub struct Envelope<T> {
    data: T,
    request_id: String,
}

fn envelope<T>(data: T) -> Envelope<T> {
    Envelope {
        data,
        request_id: Uuid::new_v4().to_string(),
    }
}

/// `DriverSubscriptionActiveDTO` — contract §4.1. `id`/`plan_id`/
/// `checkout_*` are absent for the derived `exempted` state (no subscription row).
#[derive(Serialize)]
pub struct ActiveSubscriptionDto {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    plan_id: Option<String>,
    subscription_state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    starts_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ends_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    grace_until: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    checkout_currency: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    checkout_amount: Option<String>,
    created_at: String,
    updated_at: String,
}

impl From<driver_subscriptions::Model> for ActiveSubscriptionDto {
    fn from(model: driver_subscriptions::Model) -> Self {
        Self {
            id: Some(model.id),
            plan_id: Some(model.plan_id),
            subscription_state: model.subscription_state,
            starts_at: model.starts_at,
            ends_at: model.ends_at,
            grace_until: model.grace_until,
            checkout_currency: Some(model.checkout_currency),
            checkout_amount: Some(model.checkout_amount),
            created_at: model.created_at,
            updated_at: model.updated_at,
        }
    }
}

/// Wire shape for a granted day credit (§17.3); mirrors the durable row.
#[derive(Serialize)]
pub struct DayCreditDto {
    id: String,
    driver_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    trip_id: Option<String>,
    days_credited: i32,
    reason: String,
    admin_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    applied_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    applied_subscription_id: Option<String>,
    created_at: String,
}

impl From<subscription_day_credits::Model> for DayCreditDto {
    fn from(model: subscription_day_credits::Model) -> Self {
        Self {
            id: model.id,
            driver_id: model.driver_id,
            trip_id: model.trip_id,
            days_credited: model.days_credited,
            reason: model.reason,
            admin_id: model.admin_id,
            applied_at: model.applied_at,
            applied_subscription_id: model.applied_subscription_id,
            created_at: model.created_at,
        }
    }
}

/// `AdminSubscriptionDayCreditGrantRequestDTO` — contract §4.2.
#[derive(Deserialize)]
pub struct DayCreditGrantRequest {
    #[serde(default)]
    trip_id: Option<String>,
    days_credited: i32,
    reason: String,
}

fn database_error(context: &str) -> impl Fn(sea_orm::DbErr) -> StandardError + '_ {
    move |error| StandardError::InternalServerError(format!("{context}: {error}"))
}

/// `GET /api/v1/driver/subscriptions/active` — `driver.getActiveSubscription`.
/// Returns the latest live subscription row when one exists; otherwise a
/// derived `exempted` facade when an admin exemption is currently covering the
/// driver. 404 when the driver has no live subscription nor active exemption.
pub async fn get_active(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<Json<Envelope<ActiveSubscriptionDto>>, StandardError> {
    let (_, driver, _) = identity::current_driver(&ctx, &headers).await?;
    if let Some(subscription) = driver_subscriptions::Entity::find()
        .filter(driver_subscriptions::Column::DriverId.eq(&driver.id))
        .filter(driver_subscriptions::Column::SubscriptionState.is_in([
            "active",
            "grace_period",
            "exempted",
            "overridden",
        ]))
        .order_by_desc(driver_subscriptions::Column::CreatedAt)
        .one(&ctx.db)
        .await
        .map_err(database_error("load live subscription"))?
    {
        return Ok(Json(envelope(subscription.into())));
    }
    let exemption = driver_subscription_exemptions::Entity::find()
        .filter(driver_subscription_exemptions::Column::DriverId.eq(&driver.id))
        .filter(driver_subscription_exemptions::Column::Status.eq("active"))
        .one(&ctx.db)
        .await
        .map_err(database_error("load active exemption"))?;
    let now = chrono::Utc::now();
    let Some(exemption) = exemption.filter(|row| {
        chrono::DateTime::parse_from_rfc3339(&row.starts_at)
            .map(|starts_at| starts_at <= now)
            .unwrap_or(false)
            && row.expires_at.as_deref().is_none_or(|expires_at| {
                chrono::DateTime::parse_from_rfc3339(expires_at)
                    .map(|expires_at| expires_at > now)
                    .unwrap_or(true)
            })
    }) else {
        return Err(StandardError::NotFound("no active subscription".into()));
    };
    Ok(Json(envelope(ActiveSubscriptionDto {
        id: None,
        plan_id: None,
        subscription_state: "exempted".into(),
        starts_at: Some(exemption.starts_at),
        ends_at: exemption.expires_at,
        grace_until: None,
        checkout_currency: None,
        checkout_amount: None,
        created_at: exemption.created_at.clone(),
        updated_at: exemption.created_at,
    })))
}

/// `POST /api/v1/admin/drivers/{driver_id}/subscription-day-credits` —
/// `admin.grantSubscriptionDayCredits`.
pub async fn grant_day_credits(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(driver_id): Path<String>,
    Json(body): Json<DayCreditGrantRequest>,
) -> Result<Json<Envelope<DayCreditDto>>, StandardError> {
    let admin = authorization::require_admin_permission(&ctx, &headers, MANAGE_DRIVERS).await?;
    let credit = credits::grant_day_credits(
        &ctx,
        &admin.id,
        &driver_id,
        body.trip_id.as_deref(),
        body.days_credited,
        &body.reason,
    )
    .await?;
    Ok(Json(envelope(credit.into())))
}
