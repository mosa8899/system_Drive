//! Customer trip creation with a durable price snapshot (contracts.md §8.1,
//! §10, §12.5–12.6). The server re-derives the authoritative quote at create
//! time from the same inputs as `tripEstimate` (estimates are stateless), then
//! inserts the trip in `matching` and hands off to the dispatch matcher.

use chrono::{DateTime, Utc};
use loco_rs::app::AppContext;
use rust_decimal::{Decimal, RoundingStrategy};
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, Set, TransactionTrait};
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use uuid::Uuid;

use crate::{
    controllers::{
        auth::authentication_security_and_password_recovery::AuthenticatedUser,
        error::StandardError,
    },
    domain::{
        dispatch_matching_and_offer_timeout_policy::{
            self as dispatch, DispatchAttemptOutcome, DispatchEvent,
        },
        driver_kyc_lifecycle_policy as kyc,
        vehicle_catalog_pricing_and_estimation::{self as pricing, money, GeoPoint},
    },
    models::_entities::{promotional_discounts, trips, vehicle_types},
};

/// Wire DTO returned by `customer.tripCreate` (§4.1 `TripDTO`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct TripDto {
    pub id: String,
    pub estimate_id: String,
    pub trip_state: String,
    pub customer_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub driver_id: Option<String>,
    pub gender: String,
    pub vehicle_type_id: String,
    pub settlement_method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub applied_promo_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quoted_discount_amount: Option<String>,
    pub pickup_h3_cell_8: String,
    pub pickup: GeoPointDto,
    pub dropoff: GeoPointDto,
    pub quoted_currency: String,
    pub quoted_base_fare: String,
    pub quoted_total_fare: String,
    pub dispatch_ring: i32,
    pub created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assigned_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cancelled_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct GeoPointDto {
    pub lat: f64,
    pub lng: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// Body of `customer.tripCreate` (§4.1 `CustomerTripCreateRequestDTO`).
#[derive(Debug, Deserialize)]
pub(crate) struct TripCreateRequest {
    pub pickup: GeoPointRequest,
    pub dropoff: GeoPointRequest,
    pub vehicle_type_id: String,
    pub payment_method: String,
    pub estimate_id: String,
    pub client_request_id: String,
    #[serde(default)]
    pub promo_code: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GeoPointRequest {
    pub lat: f64,
    pub lng: f64,
    #[serde(default)]
    pub text: Option<String>,
}

pub(crate) struct TripCreateOutcome {
    pub trip: TripDto,
    /// `dispatch.ride_request` to the matched driver, `trip.cancelled` to the
    /// customer when no driver was available, or `None` when matching is a no-op.
    pub event: Option<DispatchEvent>,
}

pub(crate) async fn create_trip(
    ctx: &AppContext,
    actor: &AuthenticatedUser,
    request: TripCreateRequest,
) -> Result<TripCreateOutcome, StandardError> {
    let vehicle_type_id = kyc::required(&request.vehicle_type_id, "vehicle_type_id")?;
    let estimate_id = kyc::required(&request.estimate_id, "estimate_id")?;
    let client_request_id = kyc::required(&request.client_request_id, "client_request_id")?;
    if !matches!(
        request.payment_method.as_str(),
        "cash" | "local_transfer" | "onepay"
    ) {
        return Err(StandardError::BadRequest("invalid payment_method".into()));
    }
    let pickup = GeoPoint {
        lat: request.pickup.lat,
        lng: request.pickup.lng,
    };
    let dropoff = GeoPoint {
        lat: request.dropoff.lat,
        lng: request.dropoff.lng,
    };
    pricing::validate_point(&pickup)?;
    pricing::validate_point(&dropoff)?;

    if let Some(existing) = find_existing(&ctx.db, &actor.id, &client_request_id).await? {
        return Ok(TripCreateOutcome {
            trip: to_dto(&existing),
            event: None,
        });
    }
    if has_active_trip(&ctx.db, &actor.id).await? {
        return Err(StandardError::Conflict("ERR_TRIP_ALREADY_ACTIVE".into()));
    }
    let vehicle_type = vehicle_types::Entity::find_by_id(&vehicle_type_id)
        .one(&ctx.db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("vehicle type not found".into()))?;
    if vehicle_type.status != "active" {
        return Err(StandardError::NotFound("vehicle type not found".into()));
    }

    let route = pricing::fallback_geodesic(&pickup, &dropoff)?;
    let card = pricing::active_pricing_card(&ctx.db, &vehicle_type_id, &actor.gender).await?;
    let quote = pricing::quote(&card, route)?;
    let (applied_promo_id, discount_amount) = resolve_promo(
        &ctx.db,
        &request.promo_code,
        &vehicle_type_id,
        &actor.gender,
        &quote,
    )
    .await?;
    let total_fare = quote
        .total_fare
        .checked_sub(discount_amount.unwrap_or(Decimal::ZERO))
        .unwrap_or(Decimal::ZERO)
        .max(Decimal::ZERO);

    let tx = ctx.db.begin().await.map_err(database_error)?;
    let now = Utc::now();
    let now_rfc = now.to_rfc3339();
    let trip_id = Uuid::new_v4().to_string();
    let insert = trips::ActiveModel {
        id: Set(trip_id.clone()),
        estimate_id: Set(estimate_id.clone()),
        client_request_id: Set(client_request_id.clone()),
        customer_id: Set(actor.id.clone()),
        driver_id: Set(None),
        vehicle_type_id: Set(vehicle_type_id.clone()),
        gender: Set(actor.gender.clone()),
        trip_state: Set("matching".into()),
        settlement_method: Set(request.payment_method.clone()),
        applied_promo_id: Set(applied_promo_id.clone()),
        quoted_discount_amount: Set(discount_amount.map(money)),
        pickup_lat: Set(format!("{:.6}", request.pickup.lat)),
        pickup_lng: Set(format!("{:.6}", request.pickup.lng)),
        pickup_h3_cell_8: Set(quote.route.pickup_h3_cell_8.clone()),
        dropoff_lat: Set(format!("{:.6}", request.dropoff.lat)),
        dropoff_lng: Set(format!("{:.6}", request.dropoff.lng)),
        pickup_text: Set(request.pickup.text.clone().unwrap_or_default()),
        dropoff_text: Set(request.dropoff.text.clone().unwrap_or_default()),
        estimated_distance_km: Set(money(quote.route.distance_km)),
        estimated_duration_min: Set(money(quote.route.duration_min)),
        actual_waiting_minutes: Set(None),
        calculated_waiting_fare: Set(None),
        quoted_currency: Set(quote.currency.clone()),
        quoted_total_fare: Set(money(total_fare)),
        quoted_base_fare: Set(money(quote.base_fare)),
        dispatch_ring: Set(0),
        created_at: Set(now_rfc.clone()),
        assigned_at: Set(None),
        started_at: Set(None),
        completed_at: Set(None),
        cancelled_at: Set(None),
        cancelled_by_user_id: Set(None),
        cancel_reason_code: Set(None),
        rated_at: Set(None),
    };
    let _inserted = match insert.insert(&tx).await {
        Ok(trip) => trip,
        Err(error) => {
            tx.rollback().await.map_err(database_error)?;
            if let Some(existing) = find_existing(&ctx.db, &actor.id, &client_request_id).await? {
                return Ok(TripCreateOutcome {
                    trip: to_dto(&existing),
                    event: None,
                });
            }
            return Err(database_error(error));
        }
    };
    kyc::audit(
        &tx,
        &actor.id,
        "trip_created",
        serde_json::json!({
            "trip_id": trip_id,
            "estimate_id": estimate_id,
            "client_request_id": client_request_id,
            "vehicle_type_id": vehicle_type_id,
            "settlement_method": request.payment_method,
            "applied_promo_id": applied_promo_id,
            "quoted_total_fare": money(total_fare),
        }),
    )
    .await?;
    tx.commit().await.map_err(database_error)?;

    let event = match dispatch::attempt_dispatch(ctx, &trip_id).await? {
        DispatchAttemptOutcome::OfferCreated { event, .. } => Some(event),
        DispatchAttemptOutcome::NoDriver { event, .. } => Some(event),
        DispatchAttemptOutcome::Noop => None,
    };
    let trip = trips::Entity::find_by_id(&trip_id)
        .one(&ctx.db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::InternalServerError("created trip missing".into()))?;
    Ok(TripCreateOutcome {
        trip: to_dto(&trip),
        event,
    })
}

pub(crate) fn to_dto(trip: &trips::Model) -> TripDto {
    TripDto {
        id: trip.id.clone(),
        estimate_id: trip.estimate_id.clone(),
        trip_state: trip.trip_state.clone(),
        customer_id: trip.customer_id.clone(),
        driver_id: trip.driver_id.clone(),
        gender: trip.gender.clone(),
        vehicle_type_id: trip.vehicle_type_id.clone(),
        settlement_method: trip.settlement_method.clone(),
        applied_promo_id: trip.applied_promo_id.clone(),
        quoted_discount_amount: trip.quoted_discount_amount.clone(),
        pickup_h3_cell_8: trip.pickup_h3_cell_8.clone(),
        pickup: GeoPointDto {
            lat: trip.pickup_lat.parse().unwrap_or(0.0),
            lng: trip.pickup_lng.parse().unwrap_or(0.0),
            text: (!trip.pickup_text.is_empty()).then(|| trip.pickup_text.clone()),
        },
        dropoff: GeoPointDto {
            lat: trip.dropoff_lat.parse().unwrap_or(0.0),
            lng: trip.dropoff_lng.parse().unwrap_or(0.0),
            text: (!trip.dropoff_text.is_empty()).then(|| trip.dropoff_text.clone()),
        },
        quoted_currency: trip.quoted_currency.clone(),
        quoted_base_fare: trip.quoted_base_fare.clone(),
        quoted_total_fare: trip.quoted_total_fare.clone(),
        dispatch_ring: trip.dispatch_ring,
        created_at: trip.created_at.clone(),
        assigned_at: trip.assigned_at.clone(),
        started_at: trip.started_at.clone(),
        completed_at: trip.completed_at.clone(),
        cancelled_at: trip.cancelled_at.clone(),
    }
}

async fn find_existing(
    db: &sea_orm::DatabaseConnection,
    customer_id: &str,
    client_request_id: &str,
) -> Result<Option<trips::Model>, StandardError> {
    let trip = trips::Entity::find()
        .filter(trips::Column::CustomerId.eq(customer_id))
        .filter(trips::Column::ClientRequestId.eq(client_request_id))
        .one(db)
        .await
        .map_err(database_error)?;
    Ok(trip)
}

async fn has_active_trip(
    db: &sea_orm::DatabaseConnection,
    customer_id: &str,
) -> Result<bool, StandardError> {
    let trip = trips::Entity::find()
        .filter(trips::Column::CustomerId.eq(customer_id))
        .filter(trips::Column::TripState.is_in([
            "requested",
            "matching",
            "driver_assigned",
            "arrived",
            "in_progress",
        ]))
        .one(db)
        .await
        .map_err(database_error)?;
    Ok(trip.is_some())
}

/// Resolve an optional promo code against the snapshot inputs. Returns the
/// applied promo id and the exact discount amount (fixed or percentage),
/// capped at the quote total. `None` when no code is given or nothing matches.
async fn resolve_promo(
    db: &sea_orm::DatabaseConnection,
    promo_code: &Option<String>,
    vehicle_type_id: &str,
    gender: &str,
    quote: &pricing::FareQuote,
) -> Result<(Option<String>, Option<Decimal>), StandardError> {
    let Some(code) = promo_code else {
        return Ok((None, None));
    };
    let code = code.trim();
    if code.is_empty() {
        return Ok((None, None));
    }
    let now = Utc::now();
    let Some(promo) = promotional_discounts::Entity::find()
        .filter(promotional_discounts::Column::Code.eq(code))
        .one(db)
        .await
        .map_err(database_error)?
    else {
        return Ok((None, None));
    };
    let in_window = promo.status == "active"
        && DateTime::parse_from_rfc3339(&promo.starts_at).is_ok_and(|start| start <= now)
        && DateTime::parse_from_rfc3339(&promo.ends_at).is_ok_and(|end| end > now);
    let scope_matches = promo
        .currency
        .as_deref()
        .is_none_or(|currency| currency == quote.currency)
        && promo
            .vehicle_type_id
            .as_deref()
            .is_none_or(|vehicle| vehicle == vehicle_type_id)
        && promo
            .gender
            .as_deref()
            .is_none_or(|promo_gender| promo_gender == gender);
    if !in_window || !scope_matches {
        return Ok((None, None));
    }
    let value = Decimal::from_str(&promo.discount_value).unwrap_or_default();
    let amount = match promo.discount_type.as_str() {
        "percentage" => (quote.total_fare * value / Decimal::from(100))
            .round_dp_with_strategy(3, RoundingStrategy::MidpointAwayFromZero),
        "fixed_amount" => value,
        _ => Decimal::ZERO,
    }
    .min(quote.total_fare);
    if amount <= Decimal::ZERO {
        return Ok((None, None));
    }
    Ok((Some(promo.id.clone()), Some(amount)))
}

fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("trip creation database failure: {error}"))
}
