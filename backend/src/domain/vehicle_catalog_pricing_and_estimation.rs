//! Decimal-safe vehicle pricing and deterministic fallback-route estimation.

use std::str::FromStr;

use chrono::{DateTime, Duration, Utc};
use h3o::{LatLng, Resolution};
use rust_decimal::{Decimal, RoundingStrategy};
use sea_orm::{ColumnTrait, Condition, EntityTrait, QueryFilter, QueryOrder};
use uuid::Uuid;

use crate::{controllers::error::StandardError, models::_entities::vehicle_type_pricing_cards};

pub const ESTIMATE_TTL_SECONDS: i64 = 120;

#[derive(Debug, Clone)]
pub struct GeoPoint {
    pub lat: f64,
    pub lng: f64,
}

#[derive(Debug, Clone)]
pub struct RouteEstimate {
    pub distance_km: Decimal,
    pub duration_min: Decimal,
    pub pickup_h3_cell_8: String,
}

#[derive(Debug, Clone)]
pub struct FareQuote {
    pub estimate_id: String,
    pub currency: String,
    pub base_fare: Decimal,
    pub total_fare: Decimal,
    pub route: RouteEstimate,
    pub expires_at: DateTime<Utc>,
}

pub fn validate_point(point: &GeoPoint) -> Result<(), StandardError> {
    if !point.lat.is_finite()
        || !point.lng.is_finite()
        || !(-90.0..=90.0).contains(&point.lat)
        || !(-180.0..=180.0).contains(&point.lng)
    {
        return Err(StandardError::BadRequest(
            "invalid pickup or dropoff coordinates".into(),
        ));
    }
    Ok(())
}

pub fn fallback_geodesic(
    pickup: &GeoPoint,
    dropoff: &GeoPoint,
) -> Result<RouteEstimate, StandardError> {
    validate_point(pickup)?;
    validate_point(dropoff)?;
    let lat1 = pickup.lat.to_radians();
    let lat2 = dropoff.lat.to_radians();
    let delta_lat = (dropoff.lat - pickup.lat).to_radians();
    let delta_lng = (dropoff.lng - pickup.lng).to_radians();
    let a =
        (delta_lat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (delta_lng / 2.0).sin().powi(2);
    let distance = 6_371.008_8_f64 * (2.0 * a.sqrt().atan2((1.0 - a).sqrt()));
    let pickup_h3_cell_8 = LatLng::new(pickup.lat, pickup.lng)
        .map_err(|_| StandardError::BadRequest("invalid pickup coordinates".into()))?
        .to_cell(Resolution::Eight)
        .to_string();
    let distance_km = Decimal::from_str(&format!("{distance:.6}"))
        .map_err(|_| StandardError::InternalServerError("convert route distance".into()))?;
    // 30 km/h is deliberately conservative and only used while routing is unavailable.
    let duration_min = (distance_km * Decimal::from(2)).max(Decimal::ONE);
    Ok(RouteEstimate {
        distance_km,
        duration_min,
        pickup_h3_cell_8,
    })
}

fn decimal(value: &str, name: &str) -> Result<Decimal, StandardError> {
    let parsed = Decimal::from_str(value)
        .map_err(|_| StandardError::BadRequest(format!("{name} must be a decimal string")))?;
    if parsed.is_sign_negative() {
        return Err(StandardError::BadRequest(format!(
            "{name} must not be negative"
        )));
    }
    Ok(parsed)
}

pub fn money(value: Decimal) -> String {
    value
        .round_dp_with_strategy(3, RoundingStrategy::MidpointAwayFromZero)
        .to_string()
}

pub async fn active_pricing_card(
    db: &sea_orm::DatabaseConnection,
    vehicle_type_id: &str,
    gender: &str,
) -> Result<vehicle_type_pricing_cards::Model, StandardError> {
    let now = Utc::now().to_rfc3339();
    vehicle_type_pricing_cards::Entity::find()
        .filter(vehicle_type_pricing_cards::Column::VehicleTypeId.eq(vehicle_type_id))
        .filter(vehicle_type_pricing_cards::Column::Gender.eq(gender))
        .filter(vehicle_type_pricing_cards::Column::Status.eq("active"))
        .filter(vehicle_type_pricing_cards::Column::ValidFrom.lte(now.clone()))
        .filter(
            Condition::any()
                .add(vehicle_type_pricing_cards::Column::ValidTo.is_null())
                .add(vehicle_type_pricing_cards::Column::ValidTo.gt(now)),
        )
        .order_by_desc(vehicle_type_pricing_cards::Column::ValidFrom)
        .one(db)
        .await
        .map_err(|error| StandardError::InternalServerError(format!("load pricing card: {error}")))?
        .ok_or_else(|| StandardError::NotFound("active pricing card not found".into()))
}

pub fn quote(
    card: &vehicle_type_pricing_cards::Model,
    route: RouteEstimate,
) -> Result<FareQuote, StandardError> {
    let base_fare = decimal(&card.base_fare, "base_fare")?;
    let per_km = decimal(&card.per_km, "per_km")?;
    let per_minute = decimal(&card.per_minute, "per_minute")?;
    let min_fare = decimal(&card.min_fare, "min_fare")?;
    let total_fare =
        (base_fare + route.distance_km * per_km + route.duration_min * per_minute).max(min_fare);
    Ok(FareQuote {
        estimate_id: Uuid::new_v4().to_string(),
        currency: card.currency.clone(),
        base_fare,
        total_fare,
        route,
        expires_at: Utc::now() + Duration::seconds(ESTIMATE_TTL_SECONDS),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_route_is_h3_backed_and_decimal_safe() {
        let route = fallback_geodesic(
            &GeoPoint {
                lat: 32.8872,
                lng: 13.1913,
            },
            &GeoPoint {
                lat: 32.8133,
                lng: 13.1655,
            },
        )
        .expect("route");
        assert!(route.distance_km > Decimal::ZERO);
        assert!(route.duration_min >= Decimal::ONE);
        assert!(!route.pickup_h3_cell_8.is_empty());
    }

    #[test]
    fn money_rounds_to_three_places_without_float_arithmetic() {
        assert_eq!(money(Decimal::from_str("1.2345").unwrap()), "1.235");
    }
}
