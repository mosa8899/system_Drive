//! Subscription exemptions and discount grant lifecycle (§2.10, §8.6, §10).
//! Non-paid subscription paths implementable while MyPay stays blocked (§14):
//! admin exemption grant/revoke and discount grant/expire, audited + atomic.

use chrono::{DateTime, Utc};
use loco_rs::app::AppContext;
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, QueryOrder, Set,
    TransactionTrait,
};
use std::str::FromStr;
use uuid::Uuid;

use crate::controllers::auth::authentication_security_and_password_recovery as authz;
use crate::controllers::error::StandardError;
use crate::models::_entities::{
    driver_subscription_discount_grants, driver_subscription_exemptions, driver_subscriptions,
    drivers, subscription_plans,
};

/// Bitmask values pinned by `docs/contracts.md` §3.
pub(crate) const MANAGE_EXEMPTIONS: i64 = 512;
pub(crate) const MANAGE_SUBSCRIPTION_DISCOUNTS: i64 = 1024;
pub(crate) const MANAGE_DRIVER_VEHICLE_CHANGES: i64 = 2048;

/// Resolve the authenticated admin's id after enforcing the permission bit.
pub(crate) async fn require_admin(
    ctx: &AppContext,
    headers: &axum::http::HeaderMap,
    permission: i64,
) -> Result<String, StandardError> {
    let admin = authz::require_admin_permission(ctx, headers, permission).await?;
    Ok(admin.id)
}

/// Canonical discount kinds from `AdminSubscriptionDiscountGrantRequestDTO` §4.2.
pub(crate) const DISCOUNT_TYPES: [&str; 2] = ["percentage", "fixed_amount"];

/// Validate a required non-empty string field, trimming surrounding whitespace.
pub(crate) fn required(value: &str, field: &str) -> Result<String, StandardError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(StandardError::BadRequest(format!("{field} is required")));
    }
    Ok(value.to_string())
}

/// Parse an RFC3339 timestamp into UTC, rejecting any other representation.
pub(crate) fn parse_time(value: &str, field: &str) -> Result<DateTime<Utc>, StandardError> {
    DateTime::parse_from_rfc3339(value)
        .map(|time| time.with_timezone(&Utc))
        .map_err(|_| StandardError::BadRequest(format!("{field} must be RFC3339")))
}

/// Map SeaORM failures to a safe internal error without leaking SQL details.
pub(crate) fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("subscription DB failure: {error}"))
}

/// True when two `[start, end)` windows overlap; `None` end is open-ended.
fn exemption_overlaps(window: &(String, Option<String>), other: &(String, Option<String>)) -> bool {
    let sentinel = "9999-12-31T00:00:00Z".to_string();
    let end_a = window.1.clone().unwrap_or_else(|| sentinel.clone());
    let end_b = other.1.clone().unwrap_or(sentinel);
    window.0 < end_b && other.0 < end_a
}

/// Grant an administrative exemption after the overlap guard. Overlapping an
/// already-active exemption yields `ERR_EXEMPTION_ALREADY_ACTIVE`; an
/// unapproved driver yields `ERR_DRIVER_NOT_APPROVED` (§7, FSM §8.6).
pub(crate) async fn grant_exemption(
    ctx: &AppContext,
    admin_id: &str,
    driver_id: &str,
    reason: &str,
    starts_at: &str,
    expires_at: Option<&str>,
) -> Result<driver_subscription_exemptions::Model, StandardError> {
    let reason = required(reason, "reason")?;
    let starts_dt = parse_time(starts_at, "starts_at")?;
    let starts = starts_dt.to_rfc3339();
    let expires_dt = expires_at
        .map(|value| parse_time(value, "expires_at"))
        .transpose()?;
    let expires = expires_dt.map(|time| time.to_rfc3339());
    if expires.as_deref().is_some_and(|end| end <= starts.as_str()) {
        return Err(StandardError::BadRequest(
            "expires_at must follow starts_at".into(),
        ));
    }
    let driver = drivers::Entity::find_by_id(driver_id)
        .one(&ctx.db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("driver not found".into()))?;
    if driver.kyc_state != "approved" {
        return Err(StandardError::ForbiddenCode(
            "ERR_DRIVER_NOT_APPROVED".into(),
        ));
    }
    let existing = driver_subscription_exemptions::Entity::find()
        .filter(driver_subscription_exemptions::Column::DriverId.eq(driver_id))
        .filter(driver_subscription_exemptions::Column::Status.eq("active"))
        .all(&ctx.db)
        .await
        .map_err(database_error)?;
    let window = (starts.clone(), expires.clone());
    if existing
        .iter()
        .any(|row| exemption_overlaps(&window, &(row.starts_at.clone(), row.expires_at.clone())))
    {
        return Err(StandardError::Conflict(
            "ERR_EXEMPTION_ALREADY_ACTIVE".into(),
        ));
    }
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let now = Utc::now();
    let now_rfc = now.to_rfc3339();
    // FSM §8.6: an admin exemption flips a live subscription only once the
    // exemption window is actually open (lines 634/637 apply to `active` and
    // `grace_period`; `pending_payment` flips only on promo/system exemptions,
    // line 641). A future-dated exemption must not rewrite current state.
    let window_live = starts_dt <= now && expires_dt.as_ref().is_none_or(|expires| expires > &now);
    if window_live {
        if let Some(subscription) = driver_subscriptions::Entity::find()
            .filter(driver_subscriptions::Column::DriverId.eq(driver_id))
            .filter(
                driver_subscriptions::Column::SubscriptionState.is_in(["active", "grace_period"]),
            )
            .one(&tx)
            .await
            .map_err(database_error)?
        {
            let mut active_sub = subscription.into_active_model();
            active_sub.subscription_state = Set("exempted".into());
            active_sub.updated_at = Set(now_rfc.clone());
            active_sub.update(&tx).await.map_err(database_error)?;
        }
    }
    let exemption = driver_subscription_exemptions::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        driver_id: Set(driver_id.to_string()),
        admin_id: Set(admin_id.to_string()),
        reason: Set(reason.clone()),
        starts_at: Set(starts),
        expires_at: Set(expires),
        status: Set("active".into()),
        revoked_at: Set(None),
        created_at: Set(now_rfc),
    }
    .insert(&tx)
    .await
    .map_err(database_error)?;
    crate::domain::driver_kyc_lifecycle_policy::audit(
        &tx,
        admin_id,
        "driver_exemption_granted",
        serde_json::json!({"driver_id": driver_id, "exemption_id": exemption.id, "reason": reason}),
    )
    .await?;
    tx.commit().await.map_err(database_error)?;
    Ok(exemption)
}

/// Revoke an active exemption. A subscription currently in `exempted` because of
/// this grant returns to `pending_payment` per FSM §8.6; the audit row is
/// appended in the same transaction.
pub(crate) async fn revoke_exemption(
    ctx: &AppContext,
    admin_id: &str,
    exemption_id: &str,
    reason: &str,
) -> Result<driver_subscription_exemptions::Model, StandardError> {
    let reason = required(reason, "reason")?;
    let exemption = driver_subscription_exemptions::Entity::find_by_id(exemption_id)
        .one(&ctx.db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("exemption not found".into()))?;
    if exemption.status != "active" {
        return Err(StandardError::Conflict(
            "ERR_EXEMPTION_ALREADY_ACTIVE".into(),
        ));
    }
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let mut active = exemption.clone().into_active_model();
    active.status = Set("revoked".into());
    active.revoked_at = Set(Some(Utc::now().to_rfc3339()));
    active.update(&tx).await.map_err(database_error)?;
    // FSM §8.6: revoking an exemption transitions a linked `exempted`
    // subscription back to `pending_payment` in the same transaction.
    if let Some(subscription) = driver_subscriptions::Entity::find()
        .filter(driver_subscriptions::Column::DriverId.eq(&exemption.driver_id))
        .filter(driver_subscriptions::Column::SubscriptionState.eq("exempted"))
        .one(&tx)
        .await
        .map_err(database_error)?
    {
        let mut active_sub = subscription.into_active_model();
        active_sub.subscription_state = Set("pending_payment".into());
        active_sub.updated_at = Set(Utc::now().to_rfc3339());
        active_sub.update(&tx).await.map_err(database_error)?;
    }
    crate::domain::driver_kyc_lifecycle_policy::audit(
        &tx,
        admin_id,
        "driver_exemption_revoked",
        serde_json::json!({"exemption_id": exemption_id, "driver_id": exemption.driver_id, "reason": reason}),
    )
    .await?;
    tx.commit().await.map_err(database_error)?;
    Ok(exemption)
}

/// Input bundle for a discount grant, mirroring
/// `AdminSubscriptionDiscountGrantRequestDTO` §4.2 without the HTTP envelope.
pub(crate) struct DiscountGrantInput<'a> {
    pub(crate) driver_id: Option<&'a str>,
    pub(crate) gender: Option<&'a str>,
    pub(crate) vehicle_type_id: Option<&'a str>,
    pub(crate) plan_id: Option<&'a str>,
    pub(crate) discount_type: &'a str,
    pub(crate) discount_value: &'a str,
    pub(crate) reason: &'a str,
    pub(crate) starts_at: &'a str,
    pub(crate) expires_at: Option<&'a str>,
}

/// Grant a subscription discount scoped to `driver_id`, a `(gender,
/// vehicle_type_id)` classification, or an explicit `plan_id` that must be an
/// `active` plan (otherwise `ERR_DISCOUNT_NOT_APPLICABLE`, §7). At least one
/// scope selector is required to avoid unscoped global grants.
pub(crate) async fn grant_discount(
    ctx: &AppContext,
    admin_id: &str,
    input: DiscountGrantInput<'_>,
) -> Result<driver_subscription_discount_grants::Model, StandardError> {
    let reason = required(input.reason, "reason")?;
    let discount_type = required(input.discount_type, "discount_type")?;
    if !DISCOUNT_TYPES.contains(&discount_type.as_str()) {
        return Err(StandardError::BadRequest(
            "discount_type must be percentage or fixed_amount".into(),
        ));
    }
    let value = Decimal::from_str(&required(input.discount_value, "discount_value")?)
        .map_err(|_| StandardError::BadRequest("discount_value must be a decimal string".into()))?;
    if value.is_sign_negative() {
        return Err(StandardError::BadRequest(
            "discount_value must not be negative".into(),
        ));
    }
    if discount_type == "percentage" && value > Decimal::from(100) {
        return Err(StandardError::BadRequest(
            "percentage discount must be in (0, 100]".into(),
        ));
    }
    let starts = parse_time(input.starts_at, "starts_at")?.to_rfc3339();
    let expires = input
        .expires_at
        .map(|item| parse_time(item, "expires_at"))
        .transpose()?
        .map(|time| time.to_rfc3339());
    if expires.as_deref().is_some_and(|end| end <= starts.as_str()) {
        return Err(StandardError::BadRequest(
            "expires_at must follow starts_at".into(),
        ));
    }
    if input.driver_id.is_none()
        && input.gender.is_none()
        && input.vehicle_type_id.is_none()
        && input.plan_id.is_none()
    {
        return Err(StandardError::BadRequest(
            "a discount grant must target a driver, classification, or plan".into(),
        ));
    }
    if let Some(plan_id) = input.plan_id {
        let plan = subscription_plans::Entity::find_by_id(plan_id)
            .one(&ctx.db)
            .await
            .map_err(database_error)?
            .ok_or_else(|| StandardError::Conflict("ERR_DISCOUNT_NOT_APPLICABLE".into()))?;
        if plan.status != "active" {
            return Err(StandardError::Conflict(
                "ERR_DISCOUNT_NOT_APPLICABLE".into(),
            ));
        }
    }
    if let Some(driver_id) = input.driver_id {
        drivers::Entity::find_by_id(driver_id)
            .one(&ctx.db)
            .await
            .map_err(database_error)?
            .ok_or_else(|| StandardError::NotFound("driver not found".into()))?;
    }
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let grant = driver_subscription_discount_grants::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        driver_id: Set(input.driver_id.map(str::to_string)),
        gender: Set(input.gender.map(str::to_string)),
        vehicle_type_id: Set(input.vehicle_type_id.map(str::to_string)),
        plan_id: Set(input.plan_id.map(str::to_string)),
        admin_id: Set(admin_id.to_string()),
        discount_type: Set(discount_type),
        discount_value: Set(value.round_dp(3).to_string()),
        reason: Set(reason.clone()),
        starts_at: Set(starts),
        expires_at: Set(expires),
        status: Set("active".into()),
        created_at: Set(Utc::now().to_rfc3339()),
    }
    .insert(&tx)
    .await
    .map_err(database_error)?;
    crate::domain::driver_kyc_lifecycle_policy::audit(
        &tx,
        admin_id,
        "subscription_discount_granted",
        serde_json::json!({"grant_id": grant.id, "driver_id": input.driver_id, "reason": reason}),
    )
    .await?;
    tx.commit().await.map_err(database_error)?;
    Ok(grant)
}

/// Expire an active discount grant immediately (idempotent for already-expired).
pub(crate) async fn expire_discount(
    ctx: &AppContext,
    admin_id: &str,
    discount_id: &str,
    reason: &str,
) -> Result<driver_subscription_discount_grants::Model, StandardError> {
    let reason = required(reason, "reason")?;
    let grant = driver_subscription_discount_grants::Entity::find_by_id(discount_id)
        .one(&ctx.db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("discount grant not found".into()))?;
    if grant.status != "active" {
        return Err(StandardError::Conflict(
            "ERR_DISCOUNT_NOT_APPLICABLE".into(),
        ));
    }
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let mut active = grant.into_active_model();
    active.status = Set("expired".into());
    active.expires_at = Set(Some(Utc::now().to_rfc3339()));
    let grant = active.update(&tx).await.map_err(database_error)?;
    crate::domain::driver_kyc_lifecycle_policy::audit(
        &tx,
        admin_id,
        "subscription_discount_expired",
        serde_json::json!({"grant_id": discount_id, "reason": reason}),
    )
    .await?;
    tx.commit().await.map_err(database_error)?;
    Ok(grant)
}

/// List exemptions with optional driver filtering (admin list surface).
pub(crate) async fn list_exemptions(
    ctx: &AppContext,
    driver_id: Option<&str>,
) -> Result<Vec<driver_subscription_exemptions::Model>, StandardError> {
    let query = driver_subscription_exemptions::Entity::find()
        .order_by_desc(driver_subscription_exemptions::Column::CreatedAt);
    let query = match driver_id {
        Some(id) => query.filter(driver_subscription_exemptions::Column::DriverId.eq(id)),
        None => query,
    };
    query.all(&ctx.db).await.map_err(database_error)
}

/// List discount grants with optional driver filtering (admin list surface).
pub(crate) async fn list_discounts(
    ctx: &AppContext,
    driver_id: Option<&str>,
) -> Result<Vec<driver_subscription_discount_grants::Model>, StandardError> {
    let query = driver_subscription_discount_grants::Entity::find()
        .order_by_desc(driver_subscription_discount_grants::Column::CreatedAt);
    let query = match driver_id {
        Some(id) => query.filter(driver_subscription_discount_grants::Column::DriverId.eq(id)),
        None => query,
    };
    query.all(&ctx.db).await.map_err(database_error)
}
