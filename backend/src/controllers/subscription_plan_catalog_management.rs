//! Administrative subscription-plan catalog and driver-scoped plan discovery.

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use chrono::Utc;
use loco_rs::app::AppContext;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, QueryOrder, Set,
    TransactionTrait,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    controllers::{
        auth::authentication_security_and_password_recovery as authorization, error::StandardError,
    },
    domain::subscription_plan_catalog_policy::{
        default_effective_from, price_is_current, validate_input, SubscriptionPlanInput, ACTIVE,
        DISABLED,
    },
    models::_entities::{
        auth_audit_log, drivers, subscription_plan_prices, subscription_plans, vehicle_types,
    },
};

const MANAGE_SUBSCRIPTION_PLANS: i64 = 256;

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

#[derive(Deserialize)]
pub struct PlanUpsertRequest {
    code: String,
    gender: String,
    vehicle_type_id: String,
    duration: String,
    renewal_policy: String,
    price: PriceUpsertRequest,
    reason: String,
}
#[derive(Deserialize)]
pub struct PriceUpsertRequest {
    currency: String,
    amount: String,
    #[serde(default)]
    effective_from: Option<String>,
    #[serde(default)]
    effective_to: Option<String>,
}
#[derive(Deserialize)]
pub struct DisableRequest {
    reason: String,
}
#[derive(Serialize, Clone)]
pub struct PriceDto {
    id: String,
    currency: String,
    amount: String,
    status: String,
    effective_from: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    effective_to: Option<String>,
    reason: String,
}
#[derive(Serialize)]
pub struct PlanDto {
    id: String,
    code: String,
    gender: String,
    vehicle_type_id: String,
    duration: String,
    renewal_policy: String,
    status: String,
    price: PriceDto,
    created_at: String,
    updated_at: String,
}

pub async fn list_admin(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<Json<Envelope<Vec<PlanDto>>>, StandardError> {
    authorization::require_admin_permission(&ctx, &headers, MANAGE_SUBSCRIPTION_PLANS).await?;
    let plans = subscription_plans::Entity::find()
        .order_by_asc(subscription_plans::Column::Code)
        .all(&ctx.db)
        .await
        .map_err(database_error)?;
    let mut response = Vec::with_capacity(plans.len());
    for plan in plans {
        if let Some(price) = latest_price(&ctx.db, &plan.id).await? {
            response.push(plan_dto(plan, price));
        }
    }
    Ok(Json(envelope(response)))
}

pub async fn create(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<PlanUpsertRequest>,
) -> Result<Json<Envelope<PlanDto>>, StandardError> {
    let admin =
        authorization::require_admin_permission(&ctx, &headers, MANAGE_SUBSCRIPTION_PLANS).await?;
    Ok(Json(envelope(
        write_plan(&ctx, &admin.id, body, None).await?,
    )))
}

pub async fn update(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(plan_id): Path<String>,
    Json(body): Json<PlanUpsertRequest>,
) -> Result<Json<Envelope<PlanDto>>, StandardError> {
    let admin =
        authorization::require_admin_permission(&ctx, &headers, MANAGE_SUBSCRIPTION_PLANS).await?;
    let current = subscription_plans::Entity::find_by_id(plan_id)
        .one(&ctx.db)
        .await
        .map_err(database_error)?
        .ok_or_else(plan_not_available)?;
    Ok(Json(envelope(
        write_plan(&ctx, &admin.id, body, Some(current)).await?,
    )))
}

pub async fn disable(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(plan_id): Path<String>,
    Json(body): Json<DisableRequest>,
) -> Result<Json<Envelope<PlanDto>>, StandardError> {
    let admin =
        authorization::require_admin_permission(&ctx, &headers, MANAGE_SUBSCRIPTION_PLANS).await?;
    let reason = required(&body.reason, "reason")?;
    let current = subscription_plans::Entity::find_by_id(plan_id)
        .one(&ctx.db)
        .await
        .map_err(database_error)?
        .ok_or_else(plan_not_available)?;
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let now = Utc::now().to_rfc3339();
    let mut active = current.into_active_model();
    active.status = Set(DISABLED.into());
    active.updated_at = Set(now.clone());
    let plan = active.update(&tx).await.map_err(database_error)?;
    subscription_plan_prices::Entity::update_many()
        .col_expr(
            subscription_plan_prices::Column::Status,
            sea_orm::sea_query::Expr::value(DISABLED),
        )
        .filter(subscription_plan_prices::Column::PlanId.eq(&plan.id))
        .filter(subscription_plan_prices::Column::Status.eq(ACTIVE))
        .exec(&tx)
        .await
        .map_err(database_error)?;
    audit(
        &tx,
        &admin.id,
        "subscription_plan_disabled",
        serde_json::json!({"plan_id": plan.id, "reason": reason}),
    )
    .await?;
    tx.commit().await.map_err(database_error)?;
    let price = latest_price(&ctx.db, &plan.id)
        .await?
        .ok_or_else(plan_not_available)?;
    Ok(Json(envelope(plan_dto(plan, price))))
}

pub async fn list_for_driver(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<Json<Envelope<Vec<PlanDto>>>, StandardError> {
    let actor = authorization::authenticated_user(&ctx, &headers).await?;
    if actor.role != "driver" {
        return Err(StandardError::Forbidden("driver role required".into()));
    }
    let driver = drivers::Entity::find()
        .filter(drivers::Column::UserId.eq(actor.id))
        .one(&ctx.db)
        .await
        .map_err(database_error)?
        .ok_or_else(plan_not_available)?;
    if driver.kyc_state != "approved" || driver.is_suspended {
        return Err(plan_not_available());
    }
    let plans = subscription_plans::Entity::find()
        .filter(subscription_plans::Column::Status.eq(ACTIVE))
        .filter(subscription_plans::Column::Gender.eq(driver.gender))
        .filter(subscription_plans::Column::VehicleTypeId.eq(driver.vehicle_type_id))
        .order_by_asc(subscription_plans::Column::Duration)
        .all(&ctx.db)
        .await
        .map_err(database_error)?;
    let now = Utc::now();
    let mut response = Vec::with_capacity(plans.len());
    for plan in plans {
        if let Some(price) = current_price(&ctx.db, &plan.id, now).await? {
            response.push(plan_dto(plan, price));
        }
    }
    Ok(Json(envelope(response)))
}

async fn write_plan(
    ctx: &AppContext,
    admin_id: &str,
    body: PlanUpsertRequest,
    existing: Option<subscription_plans::Model>,
) -> Result<PlanDto, StandardError> {
    let input = validate_input(SubscriptionPlanInput {
        code: body.code,
        gender: body.gender,
        vehicle_type_id: body.vehicle_type_id,
        duration: body.duration,
        renewal_policy: body.renewal_policy,
        currency: body.price.currency,
        amount: body.price.amount,
        effective_from: default_effective_from(body.price.effective_from),
        effective_to: body.price.effective_to,
        reason: body.reason,
    })?;
    let vehicle = vehicle_types::Entity::find_by_id(&input.vehicle_type_id)
        .one(&ctx.db)
        .await
        .map_err(database_error)?
        .filter(|item| item.status == ACTIVE)
        .ok_or_else(plan_not_available)?;
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let now = Utc::now().to_rfc3339();
    let created = existing.is_none();
    let plan = match existing {
        Some(current) => {
            let mut active = current.into_active_model();
            active.code = Set(input.code.clone());
            active.gender = Set(input.gender.clone());
            active.vehicle_type_id = Set(vehicle.id);
            active.duration = Set(input.duration.clone());
            active.renewal_policy = Set(input.renewal_policy.clone());
            active.status = Set(ACTIVE.into());
            active.updated_at = Set(now.clone());
            active.update(&tx).await
        }
        None => {
            subscription_plans::ActiveModel {
                id: Set(Uuid::new_v4().to_string()),
                code: Set(input.code.clone()),
                gender: Set(input.gender.clone()),
                vehicle_type_id: Set(vehicle.id),
                duration: Set(input.duration.clone()),
                status: Set(ACTIVE.into()),
                renewal_policy: Set(input.renewal_policy.clone()),
                created_at: Set(now.clone()),
                updated_at: Set(now.clone()),
            }
            .insert(&tx)
            .await
        }
    }
    .map_err(|error| StandardError::Conflict(format!("subscription plan write failed: {error}")))?;
    if !created {
        close_latest_price(&tx, &plan.id, &input.effective_from).await?;
    }
    let price = subscription_plan_prices::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        plan_id: Set(plan.id.clone()),
        currency: Set(input.currency),
        amount: Set(input.amount),
        status: Set(ACTIVE.into()),
        effective_from: Set(input.effective_from),
        effective_to: Set(input.effective_to),
        created_by_admin_id: Set(Some(admin_id.into())),
        reason: Set(input.reason.clone()),
        created_at: Set(now),
    }
    .insert(&tx)
    .await
    .map_err(|error| {
        StandardError::Conflict(format!("subscription plan price write failed: {error}"))
    })?;
    audit(
        &tx,
        admin_id,
        if created {
            "subscription_plan_created"
        } else {
            "subscription_plan_updated"
        },
        serde_json::json!({"plan_id": plan.id, "reason": input.reason}),
    )
    .await?;
    tx.commit().await.map_err(database_error)?;
    Ok(plan_dto(plan, price))
}

async fn close_latest_price(
    tx: &sea_orm::DatabaseTransaction,
    plan_id: &str,
    next_start: &str,
) -> Result<(), StandardError> {
    let Some(current) = subscription_plan_prices::Entity::find()
        .filter(subscription_plan_prices::Column::PlanId.eq(plan_id))
        .order_by_desc(subscription_plan_prices::Column::EffectiveFrom)
        .one(tx)
        .await
        .map_err(database_error)?
    else {
        return Ok(());
    };
    if current.effective_from.as_str() >= next_start {
        return Err(StandardError::BadRequest(
            "price.effective_from must follow the latest price window".into(),
        ));
    }
    if current
        .effective_to
        .as_deref()
        .is_none_or(|end| end > next_start)
    {
        let mut active = current.into_active_model();
        active.effective_to = Set(Some(next_start.into()));
        active.update(tx).await.map_err(database_error)?;
    }
    Ok(())
}

async fn latest_price(
    db: &sea_orm::DatabaseConnection,
    plan_id: &str,
) -> Result<Option<subscription_plan_prices::Model>, StandardError> {
    subscription_plan_prices::Entity::find()
        .filter(subscription_plan_prices::Column::PlanId.eq(plan_id))
        .order_by_desc(subscription_plan_prices::Column::EffectiveFrom)
        .one(db)
        .await
        .map_err(database_error)
}
async fn current_price(
    db: &sea_orm::DatabaseConnection,
    plan_id: &str,
    now: chrono::DateTime<Utc>,
) -> Result<Option<subscription_plan_prices::Model>, StandardError> {
    let prices = subscription_plan_prices::Entity::find()
        .filter(subscription_plan_prices::Column::PlanId.eq(plan_id))
        .filter(subscription_plan_prices::Column::Status.eq(ACTIVE))
        .order_by_desc(subscription_plan_prices::Column::EffectiveFrom)
        .all(db)
        .await
        .map_err(database_error)?;
    Ok(prices
        .into_iter()
        .find(|price| price_is_current(&price.effective_from, price.effective_to.as_deref(), now)))
}
fn plan_dto(plan: subscription_plans::Model, price: subscription_plan_prices::Model) -> PlanDto {
    PlanDto {
        id: plan.id,
        code: plan.code,
        gender: plan.gender,
        vehicle_type_id: plan.vehicle_type_id,
        duration: plan.duration,
        renewal_policy: plan.renewal_policy,
        status: plan.status,
        price: PriceDto {
            id: price.id,
            currency: price.currency,
            amount: price.amount,
            status: price.status,
            effective_from: price.effective_from,
            effective_to: price.effective_to,
            reason: price.reason,
        },
        created_at: plan.created_at,
        updated_at: plan.updated_at,
    }
}
async fn audit(
    tx: &sea_orm::DatabaseTransaction,
    admin_id: &str,
    action: &str,
    payload: serde_json::Value,
) -> Result<(), StandardError> {
    auth_audit_log::ActiveModel {
        user_id: Set(Some(admin_id.into())),
        action: Set(action.into()),
        ip_address: Set(String::new()),
        user_agent: Set(String::new()),
        request_id: Set(Uuid::new_v4().to_string()),
        payload_json: Set(payload.to_string()),
        created_at: Set(Utc::now().naive_utc()),
        ..Default::default()
    }
    .insert(tx)
    .await
    .map_err(database_error)?;
    Ok(())
}
fn required(value: &str, field: &str) -> Result<String, StandardError> {
    let value = value.trim();
    if value.is_empty() {
        Err(StandardError::BadRequest(format!("{field} is required")))
    } else {
        Ok(value.into())
    }
}
fn plan_not_available() -> StandardError {
    StandardError::NotFoundCode("ERR_SUBSCRIPTION_PLAN_NOT_AVAILABLE".into())
}
fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("subscription plan database failure: {error}"))
}
