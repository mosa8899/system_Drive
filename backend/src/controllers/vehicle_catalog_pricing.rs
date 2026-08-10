//! Customer fare estimates and audited administration of vehicles and promotions.

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    response::IntoResponse,
    Json,
};
use chrono::{DateTime, Utc};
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
    domain::vehicle_catalog_pricing_and_estimation::{
        active_pricing_card, fallback_geodesic, money, quote, GeoPoint,
    },
    models::_entities::{
        auth_audit_log, promotional_discounts, subscription_plan_prices, subscription_plans,
        vehicle_type_pricing_cards, vehicle_types,
    },
};

const MANAGE_VEHICLE_TYPES: i64 = 128;
const MANAGE_SUBSCRIPTION_PLANS: i64 = 256;
const MANAGE_PROMOTIONS: i64 = 4096;

#[derive(Serialize)]
struct Envelope<T> {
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
pub struct EstimateRequest {
    pickup: Point,
    dropoff: Point,
    vehicle_type_id: String,
    #[serde(default)]
    payment_method: Option<String>,
    #[serde(default)]
    client_request_id: Option<String>,
}
#[derive(Deserialize)]
pub struct Point {
    lat: f64,
    lng: f64,
    #[serde(default)]
    text: Option<String>,
}
#[derive(Serialize)]
pub struct EstimateResponse {
    estimate_id: String,
    vehicle_type_id: String,
    gender: String,
    pickup_h3_cell_8: String,
    quoted_currency: String,
    quoted_base_fare: String,
    quoted_total_fare: String,
    estimated_distance_km: String,
    estimated_duration_min: String,
    routing_source: &'static str,
    routing_confidence: &'static str,
    expires_at: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PricingCardRequest {
    gender: String,
    base_fare: String,
    per_km: String,
    per_minute: String,
    min_fare: String,
    waiting_grace_minutes: i32,
    waiting_per_minute_fare: String,
    currency: String,
    #[serde(default)]
    valid_from: Option<String>,
}
#[derive(Deserialize)]
pub struct VehicleTypeUpsertRequest {
    code: String,
    title: String,
    sort_order: i32,
    pricing_cards: Vec<PricingCardRequest>,
    reason: String,
    #[serde(default)]
    generate_default_plans: bool,
}
#[derive(Deserialize)]
pub struct DisableRequest {
    reason: String,
}
#[derive(Serialize)]
pub struct PricingCardResponse {
    id: String,
    gender: String,
    base_fare: String,
    per_km: String,
    per_minute: String,
    min_fare: String,
    waiting_grace_minutes: i32,
    waiting_per_minute_fare: String,
    currency: String,
    status: String,
    valid_from: String,
    valid_to: Option<String>,
}
#[derive(Serialize)]
pub struct VehicleTypeResponse {
    id: String,
    code: String,
    title: String,
    status: String,
    sort_order: i32,
    pricing_cards: Vec<PricingCardResponse>,
}

#[derive(Deserialize)]
pub struct PromotionUpsertRequest {
    code: String,
    title: String,
    starts_at: String,
    ends_at: String,
    discount_type: String,
    discount_value: String,
    #[serde(default)]
    currency: Option<String>,
    #[serde(default)]
    vehicle_type_id: Option<String>,
    #[serde(default)]
    gender: Option<String>,
    reason: String,
}
#[derive(Serialize)]
pub struct PromotionResponse {
    id: String,
    code: String,
    title: String,
    status: String,
    starts_at: String,
    ends_at: String,
    discount_type: String,
    discount_value: String,
    currency: Option<String>,
    vehicle_type_id: Option<String>,
    gender: Option<String>,
    reason: String,
}

fn require_nonempty(value: &str, name: &str) -> Result<(), StandardError> {
    if value.trim().is_empty() {
        Err(StandardError::BadRequest(format!("{name} is required")))
    } else {
        Ok(())
    }
}
fn valid_gender(gender: &str) -> bool {
    matches!(gender, "male" | "female")
}
fn valid_money(value: &str, name: &str) -> Result<(), StandardError> {
    let parsed: rust_decimal::Decimal = value
        .parse()
        .map_err(|_| StandardError::BadRequest(format!("{name} must be a decimal string")))?;
    if parsed.is_sign_negative() {
        return Err(StandardError::BadRequest(format!(
            "{name} must not be negative"
        )));
    }
    Ok(())
}

fn validate_cards(cards: &[PricingCardRequest]) -> Result<(), StandardError> {
    if cards.is_empty() {
        return Err(StandardError::BadRequest(
            "at least one pricing card is required".into(),
        ));
    }
    for card in cards {
        if !valid_gender(&card.gender) || card.waiting_grace_minutes < 0 {
            return Err(StandardError::BadRequest(
                "invalid pricing card scope".into(),
            ));
        }
        for (value, name) in [
            (&card.base_fare, "base_fare"),
            (&card.per_km, "per_km"),
            (&card.per_minute, "per_minute"),
            (&card.min_fare, "min_fare"),
            (&card.waiting_per_minute_fare, "waiting_per_minute_fare"),
        ] {
            valid_money(value, name)?;
        }
        if card.currency.trim().len() != 3 {
            return Err(StandardError::BadRequest(
                "currency must be a three-letter code".into(),
            ));
        }
    }
    Ok(())
}

fn card_dto(card: vehicle_type_pricing_cards::Model) -> PricingCardResponse {
    PricingCardResponse {
        id: card.id,
        gender: card.gender,
        base_fare: card.base_fare,
        per_km: card.per_km,
        per_minute: card.per_minute,
        min_fare: card.min_fare,
        waiting_grace_minutes: card.waiting_grace_minutes,
        waiting_per_minute_fare: card.waiting_per_minute_fare,
        currency: card.currency,
        status: card.status,
        valid_from: card.valid_from,
        valid_to: card.valid_to,
    }
}
fn promotion_dto(p: promotional_discounts::Model) -> PromotionResponse {
    PromotionResponse {
        id: p.id,
        code: p.code,
        title: p.title,
        status: p.status,
        starts_at: p.starts_at,
        ends_at: p.ends_at,
        discount_type: p.discount_type,
        discount_value: p.discount_value,
        currency: p.currency,
        vehicle_type_id: p.vehicle_type_id,
        gender: p.gender,
        reason: p.reason,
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
        ip_address: Set("administrative-api".into()),
        user_agent: Set(String::new()),
        request_id: Set(Uuid::new_v4().to_string()),
        payload_json: Set(payload.to_string()),
        created_at: Set(Utc::now().naive_utc()),
        ..Default::default()
    }
    .insert(tx)
    .await
    .map_err(|e| StandardError::InternalServerError(format!("catalog audit: {e}")))?;
    Ok(())
}

pub async fn estimate_trip(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<EstimateRequest>,
) -> Result<impl IntoResponse, StandardError> {
    let user = authorization::authenticated_user(&ctx, &headers).await?;
    let _ = (
        &body.payment_method,
        &body.client_request_id,
        &body.pickup.text,
        &body.dropoff.text,
    );
    if user.role != "customer" {
        return Err(StandardError::Forbidden("customer role required".into()));
    }
    require_nonempty(&body.vehicle_type_id, "vehicle_type_id")?;
    let pickup = GeoPoint {
        lat: body.pickup.lat,
        lng: body.pickup.lng,
    };
    let dropoff = GeoPoint {
        lat: body.dropoff.lat,
        lng: body.dropoff.lng,
    };
    let vehicle = vehicle_types::Entity::find_by_id(&body.vehicle_type_id)
        .one(&ctx.db)
        .await
        .map_err(|e| StandardError::InternalServerError(format!("load vehicle type: {e}")))?
        .filter(|v| v.status == "active")
        .ok_or_else(|| StandardError::NotFound("active vehicle type not found".into()))?;
    let route = fallback_geodesic(&pickup, &dropoff)?;
    let card = active_pricing_card(&ctx.db, &vehicle.id, &user.gender).await?;
    let quote = quote(&card, route)?;
    Ok(Json(envelope(EstimateResponse {
        estimate_id: quote.estimate_id,
        vehicle_type_id: vehicle.id,
        gender: user.gender,
        pickup_h3_cell_8: quote.route.pickup_h3_cell_8,
        quoted_currency: quote.currency,
        quoted_base_fare: money(quote.base_fare),
        quoted_total_fare: money(quote.total_fare),
        estimated_distance_km: money(quote.route.distance_km),
        estimated_duration_min: money(quote.route.duration_min),
        routing_source: "fallback_geodesic",
        routing_confidence: "low",
        expires_at: quote.expires_at.to_rfc3339(),
    })))
}

pub async fn list_vehicle_types(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    authorization::require_admin_permission(&ctx, &headers, MANAGE_VEHICLE_TYPES).await?;
    let vehicles = vehicle_types::Entity::find()
        .order_by_asc(vehicle_types::Column::SortOrder)
        .all(&ctx.db)
        .await
        .map_err(|e| StandardError::InternalServerError(format!("list vehicle types: {e}")))?;
    let mut result = Vec::with_capacity(vehicles.len());
    for vehicle in vehicles {
        let cards = vehicle_type_pricing_cards::Entity::find()
            .filter(vehicle_type_pricing_cards::Column::VehicleTypeId.eq(&vehicle.id))
            .order_by_desc(vehicle_type_pricing_cards::Column::ValidFrom)
            .all(&ctx.db)
            .await
            .map_err(|e| StandardError::InternalServerError(format!("list pricing cards: {e}")))?;
        result.push(VehicleTypeResponse {
            id: vehicle.id,
            code: vehicle.code,
            title: vehicle.title,
            status: vehicle.status,
            sort_order: vehicle.sort_order,
            pricing_cards: cards.into_iter().map(card_dto).collect(),
        });
    }
    Ok(Json(envelope(result)))
}

async fn write_vehicle(
    ctx: &AppContext,
    admin_id: &str,
    request: VehicleTypeUpsertRequest,
    existing: Option<vehicle_types::Model>,
) -> Result<VehicleTypeResponse, StandardError> {
    require_nonempty(&request.code, "code")?;
    require_nonempty(&request.title, "title")?;
    require_nonempty(&request.reason, "reason")?;
    validate_cards(&request.pricing_cards)?;
    let is_update = existing.is_some();
    let code = request.code.trim().to_ascii_uppercase();
    let tx = ctx.db.begin().await.map_err(|e| {
        StandardError::InternalServerError(format!("begin vehicle transaction: {e}"))
    })?;
    let now = Utc::now().to_rfc3339();
    let vehicle = match existing {
        Some(current) => {
            let mut active = current.into_active_model();
            active.code = Set(code.clone());
            active.title = Set(request.title.clone());
            active.sort_order = Set(request.sort_order);
            active.updated_at = Set(now.clone());
            active.update(&tx).await
        }
        None => {
            vehicle_types::ActiveModel {
                id: Set(Uuid::new_v4().to_string()),
                code: Set(code.clone()),
                title: Set(request.title.clone()),
                status: Set("active".into()),
                sort_order: Set(request.sort_order),
                created_at: Set(now.clone()),
                updated_at: Set(now.clone()),
            }
            .insert(&tx)
            .await
        }
    }
    .map_err(|e| StandardError::Conflict(format!("vehicle type write failed: {e}")))?;
    let mut cards = Vec::new();
    for request_card in request.pricing_cards {
        let card = vehicle_type_pricing_cards::ActiveModel {
            id: Set(Uuid::new_v4().to_string()),
            vehicle_type_id: Set(vehicle.id.clone()),
            gender: Set(request_card.gender),
            base_fare: Set(request_card.base_fare),
            per_km: Set(request_card.per_km),
            per_minute: Set(request_card.per_minute),
            min_fare: Set(request_card.min_fare),
            waiting_grace_minutes: Set(request_card.waiting_grace_minutes),
            waiting_per_minute_fare: Set(request_card.waiting_per_minute_fare),
            currency: Set(request_card.currency.to_ascii_uppercase()),
            status: Set("active".into()),
            valid_from: Set(request_card.valid_from.unwrap_or_else(|| now.clone())),
            valid_to: Set(None),
            created_by_admin_id: Set(Some(admin_id.into())),
            reason: Set(request.reason.clone()),
        }
        .insert(&tx)
        .await
        .map_err(|e| StandardError::Conflict(format!("pricing card write failed: {e}")))?;
        cards.push(card_dto(card));
    }
    if request.generate_default_plans {
        for card in &cards {
            for duration in ["monthly", "semi_annual", "annual"] {
                let plan = subscription_plans::ActiveModel {
                    id: Set(Uuid::new_v4().to_string()),
                    code: Set(format!("{}_{}_{}", vehicle.code, card.gender, duration)),
                    gender: Set(card.gender.clone()),
                    vehicle_type_id: Set(vehicle.id.clone()),
                    duration: Set(duration.into()),
                    status: Set("disabled".into()),
                    renewal_policy: Set("manual".into()),
                    created_at: Set(now.clone()),
                    updated_at: Set(now.clone()),
                }
                .insert(&tx)
                .await
                .map_err(|e| StandardError::Conflict(format!("default plan write failed: {e}")))?;
                subscription_plan_prices::ActiveModel {
                    id: Set(Uuid::new_v4().to_string()),
                    plan_id: Set(plan.id),
                    currency: Set(card.currency.clone()),
                    amount: Set("0.000".into()),
                    status: Set("disabled".into()),
                    effective_from: Set(now.clone()),
                    effective_to: Set(None),
                    created_by_admin_id: Set(Some(admin_id.into())),
                    reason: Set(request.reason.clone()),
                    created_at: Set(now.clone()),
                }
                .insert(&tx)
                .await
                .map_err(|e| {
                    StandardError::Conflict(format!("default plan price write failed: {e}"))
                })?;
            }
        }
    }
    audit(
        &tx,
        admin_id,
        if is_update {
            "vehicle_type_updated"
        } else {
            "vehicle_type_created"
        },
        serde_json::json!({"vehicle_type_id": vehicle.id, "code": code, "reason": request.reason}),
    )
    .await?;
    tx.commit().await.map_err(|e| {
        StandardError::InternalServerError(format!("commit vehicle transaction: {e}"))
    })?;
    Ok(VehicleTypeResponse {
        id: vehicle.id,
        code: vehicle.code,
        title: vehicle.title,
        status: vehicle.status,
        sort_order: vehicle.sort_order,
        pricing_cards: cards,
    })
}

pub async fn create_vehicle_type(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<VehicleTypeUpsertRequest>,
) -> Result<impl IntoResponse, StandardError> {
    let admin =
        authorization::require_admin_permission(&ctx, &headers, MANAGE_VEHICLE_TYPES).await?;
    if body.generate_default_plans {
        authorization::require_admin_permission(&ctx, &headers, MANAGE_SUBSCRIPTION_PLANS).await?;
    }
    Ok(Json(envelope(
        write_vehicle(&ctx, &admin.id, body, None).await?,
    )))
}
pub async fn update_vehicle_type(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<VehicleTypeUpsertRequest>,
) -> Result<impl IntoResponse, StandardError> {
    let admin =
        authorization::require_admin_permission(&ctx, &headers, MANAGE_VEHICLE_TYPES).await?;
    if body.generate_default_plans {
        authorization::require_admin_permission(&ctx, &headers, MANAGE_SUBSCRIPTION_PLANS).await?;
    }
    let current = vehicle_types::Entity::find_by_id(&id)
        .one(&ctx.db)
        .await
        .map_err(|e| StandardError::InternalServerError(format!("load vehicle type: {e}")))?
        .ok_or_else(|| StandardError::NotFound("vehicle type not found".into()))?;
    Ok(Json(envelope(
        write_vehicle(&ctx, &admin.id, body, Some(current)).await?,
    )))
}
pub async fn disable_vehicle_type(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<DisableRequest>,
) -> Result<impl IntoResponse, StandardError> {
    require_nonempty(&body.reason, "reason")?;
    let admin =
        authorization::require_admin_permission(&ctx, &headers, MANAGE_VEHICLE_TYPES).await?;
    let current = vehicle_types::Entity::find_by_id(&id)
        .one(&ctx.db)
        .await
        .map_err(|e| StandardError::InternalServerError(format!("load vehicle type: {e}")))?
        .ok_or_else(|| StandardError::NotFound("vehicle type not found".into()))?;
    let tx =
        ctx.db.begin().await.map_err(|e| {
            StandardError::InternalServerError(format!("begin vehicle disable: {e}"))
        })?;
    let mut active = current.into_active_model();
    active.status = Set("disabled".into());
    active.updated_at = Set(Utc::now().to_rfc3339());
    let vehicle = active
        .update(&tx)
        .await
        .map_err(|e| StandardError::InternalServerError(format!("disable vehicle type: {e}")))?;
    audit(
        &tx,
        &admin.id,
        "vehicle_type_disabled",
        serde_json::json!({"vehicle_type_id": id, "reason": body.reason}),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| StandardError::InternalServerError(format!("commit vehicle disable: {e}")))?;
    Ok(Json(envelope(VehicleTypeResponse {
        id: vehicle.id,
        code: vehicle.code,
        title: vehicle.title,
        status: vehicle.status,
        sort_order: vehicle.sort_order,
        pricing_cards: vec![],
    })))
}

fn validate_promotion(request: &PromotionUpsertRequest) -> Result<(), StandardError> {
    require_nonempty(&request.code, "code")?;
    require_nonempty(&request.title, "title")?;
    require_nonempty(&request.reason, "reason")?;
    if !matches!(
        request.discount_type.as_str(),
        "percentage" | "fixed_amount"
    ) {
        return Err(StandardError::BadRequest("invalid discount_type".into()));
    }
    valid_money(&request.discount_value, "discount_value")?;
    let value: rust_decimal::Decimal = request.discount_value.parse().unwrap();
    if request.discount_type == "percentage"
        && (value.is_zero() || value > rust_decimal::Decimal::from(100))
    {
        return Err(StandardError::BadRequest(
            "percentage must be in (0, 100]".into(),
        ));
    }
    if request.discount_type == "fixed_amount"
        && request.currency.as_deref().is_none_or(str::is_empty)
    {
        return Err(StandardError::BadRequest(
            "fixed_amount requires currency".into(),
        ));
    }
    if let Some(gender) = &request.gender {
        if !valid_gender(gender) {
            return Err(StandardError::BadRequest("invalid promotion gender".into()));
        }
    }
    let start = DateTime::parse_from_rfc3339(&request.starts_at)
        .map_err(|_| StandardError::BadRequest("starts_at must be RFC3339".into()))?;
    let end = DateTime::parse_from_rfc3339(&request.ends_at)
        .map_err(|_| StandardError::BadRequest("ends_at must be RFC3339".into()))?;
    if end <= start {
        return Err(StandardError::BadRequest(
            "ends_at must follow starts_at".into(),
        ));
    }
    Ok(())
}
async fn write_promotion(
    ctx: &AppContext,
    admin_id: &str,
    request: PromotionUpsertRequest,
    existing: Option<promotional_discounts::Model>,
) -> Result<PromotionResponse, StandardError> {
    validate_promotion(&request)?;
    let is_update = existing.is_some();
    let tx = ctx.db.begin().await.map_err(|e| {
        StandardError::InternalServerError(format!("begin promotion transaction: {e}"))
    })?;
    let now = Utc::now().to_rfc3339();
    let code = request.code.trim().to_ascii_uppercase();
    let promotion = match existing {
        Some(current) => {
            let mut active = current.into_active_model();
            active.code = Set(code.clone());
            active.title = Set(request.title.clone());
            active.starts_at = Set(request.starts_at.clone());
            active.ends_at = Set(request.ends_at.clone());
            active.discount_type = Set(request.discount_type.clone());
            active.discount_value = Set(request.discount_value.clone());
            active.currency = Set(request.currency.clone().map(|v| v.to_ascii_uppercase()));
            active.vehicle_type_id = Set(request.vehicle_type_id.clone());
            active.gender = Set(request.gender.clone());
            active.reason = Set(request.reason.clone());
            active.updated_at = Set(now.clone());
            active.update(&tx).await
        }
        None => {
            promotional_discounts::ActiveModel {
                id: Set(Uuid::new_v4().to_string()),
                code: Set(code.clone()),
                title: Set(request.title.clone()),
                status: Set("active".into()),
                starts_at: Set(request.starts_at.clone()),
                ends_at: Set(request.ends_at.clone()),
                discount_type: Set(request.discount_type.clone()),
                discount_value: Set(request.discount_value.clone()),
                currency: Set(request.currency.clone().map(|v| v.to_ascii_uppercase())),
                vehicle_type_id: Set(request.vehicle_type_id.clone()),
                gender: Set(request.gender.clone()),
                created_by_admin_id: Set(Some(admin_id.into())),
                reason: Set(request.reason.clone()),
                created_at: Set(now.clone()),
                updated_at: Set(now.clone()),
            }
            .insert(&tx)
            .await
        }
    }
    .map_err(|e| StandardError::Conflict(format!("promotion write failed: {e}")))?;
    audit(
        &tx,
        admin_id,
        if is_update {
            "promotion_updated"
        } else {
            "promotion_created"
        },
        serde_json::json!({"promotion_id": promotion.id, "code": code, "reason": request.reason}),
    )
    .await?;
    tx.commit().await.map_err(|e| {
        StandardError::InternalServerError(format!("commit promotion transaction: {e}"))
    })?;
    Ok(promotion_dto(promotion))
}
pub async fn list_promotions(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    authorization::require_admin_permission(&ctx, &headers, MANAGE_PROMOTIONS).await?;
    let promotions = promotional_discounts::Entity::find()
        .order_by_desc(promotional_discounts::Column::StartsAt)
        .all(&ctx.db)
        .await
        .map_err(|e| StandardError::InternalServerError(format!("list promotions: {e}")))?;
    Ok(Json(envelope(
        promotions
            .into_iter()
            .map(promotion_dto)
            .collect::<Vec<_>>(),
    )))
}
pub async fn create_promotion(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<PromotionUpsertRequest>,
) -> Result<impl IntoResponse, StandardError> {
    let admin = authorization::require_admin_permission(&ctx, &headers, MANAGE_PROMOTIONS).await?;
    Ok(Json(envelope(
        write_promotion(&ctx, &admin.id, body, None).await?,
    )))
}
pub async fn update_promotion(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<PromotionUpsertRequest>,
) -> Result<impl IntoResponse, StandardError> {
    let admin = authorization::require_admin_permission(&ctx, &headers, MANAGE_PROMOTIONS).await?;
    let current = promotional_discounts::Entity::find_by_id(&id)
        .one(&ctx.db)
        .await
        .map_err(|e| StandardError::InternalServerError(format!("load promotion: {e}")))?
        .ok_or_else(|| StandardError::NotFound("promotion not found".into()))?;
    Ok(Json(envelope(
        write_promotion(&ctx, &admin.id, body, Some(current)).await?,
    )))
}
pub async fn disable_promotion(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<DisableRequest>,
) -> Result<impl IntoResponse, StandardError> {
    require_nonempty(&body.reason, "reason")?;
    let admin = authorization::require_admin_permission(&ctx, &headers, MANAGE_PROMOTIONS).await?;
    let current = promotional_discounts::Entity::find_by_id(&id)
        .one(&ctx.db)
        .await
        .map_err(|e| StandardError::InternalServerError(format!("load promotion: {e}")))?
        .ok_or_else(|| StandardError::NotFound("promotion not found".into()))?;
    let tx =
        ctx.db.begin().await.map_err(|e| {
            StandardError::InternalServerError(format!("begin promotion disable: {e}"))
        })?;
    let mut active = current.into_active_model();
    active.status = Set("disabled".into());
    active.reason = Set(body.reason.clone());
    active.updated_at = Set(Utc::now().to_rfc3339());
    let promotion = active
        .update(&tx)
        .await
        .map_err(|e| StandardError::InternalServerError(format!("disable promotion: {e}")))?;
    audit(
        &tx,
        &admin.id,
        "promotion_disabled",
        serde_json::json!({"promotion_id": id, "reason": body.reason}),
    )
    .await?;
    tx.commit().await.map_err(|e| {
        StandardError::InternalServerError(format!("commit promotion disable: {e}"))
    })?;
    Ok(Json(envelope(promotion_dto(promotion))))
}
