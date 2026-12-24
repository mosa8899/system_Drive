//! Customer and driver operational actions that belong to an existing trip.
//!
//! This module owns the durable rating and panic-incident invariants used by
//! the Phase 14 native applications.  Controllers authenticate and publish
//! events; this policy verifies trip membership and commits the record first.

use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, Set, TransactionTrait,
};
use serde::Serialize;
use serde_json::json;
use uuid::Uuid;

use crate::{
    controllers::error::StandardError,
    models::_entities::{drivers, panic_audit_log, panic_incidents, trip_ratings, trips},
};

/// Public, contract-shaped panic incident projection.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct PanicIncidentDto {
    pub id: String,
    pub trip_id: Option<String>,
    pub actor_user_id: String,
    pub actor_role: String,
    pub state: String,
    pub lat: String,
    pub lng: String,
    pub accuracy_m: Option<String>,
    pub created_at: String,
    pub acknowledged_at: Option<String>,
    pub resolved_at: Option<String>,
}

/// Recipients receive the server-authoritative panic event after commit.
#[derive(Clone, Debug)]
pub(crate) struct PanicCreateOutcome {
    pub incident: PanicIncidentDto,
    pub recipients: Vec<String>,
}

/// Creates a customer rating for exactly one completed trip.
pub(crate) async fn create_trip_rating(
    db: &sea_orm::DatabaseConnection,
    customer_id: &str,
    trip_id: &str,
    rating: i32,
    comment: Option<&str>,
) -> Result<(), StandardError> {
    if !(1..=5).contains(&rating) {
        return Err(StandardError::BadRequest(
            "rating must be between 1 and 5".into(),
        ));
    }
    let transaction = db.begin().await.map_err(database_error)?;
    let trip = owned_customer_trip(&transaction, customer_id, trip_id).await?;
    if trip.trip_state != "completed" {
        return Err(StandardError::Conflict("ERR_TRIP_INVALID_STATE".into()));
    }
    let driver_id = trip
        .driver_id
        .clone()
        .ok_or_else(|| StandardError::Conflict("ERR_TRIP_INVALID_STATE".into()))?;
    if trip_ratings::Entity::find()
        .filter(trip_ratings::Column::TripId.eq(trip_id))
        .one(&transaction)
        .await
        .map_err(database_error)?
        .is_some()
    {
        return Err(StandardError::Conflict("ERR_TRIP_INVALID_STATE".into()));
    }
    let now = Utc::now().naive_utc();
    trip_ratings::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        trip_id: Set(trip.id.clone()),
        customer_id: Set(customer_id.to_string()),
        driver_id: Set(driver_id),
        rating_value: Set(rating),
        comment: Set(normalize_optional_text(comment, 1_000)?),
        created_at: Set(now.to_string()),
        updated_at: Set(now.to_string()),
    }
    .insert(&transaction)
    .await
    .map_err(database_error)?;
    let mut active_trip = trip.into_active_model();
    active_trip.trip_state = Set("rated".into());
    active_trip.rated_at = Set(Some(now.to_string()));
    active_trip
        .update(&transaction)
        .await
        .map_err(database_error)?;
    transaction.commit().await.map_err(database_error)
}

/// Persists a panic incident for a trip participant and returns authorised
/// participants to notify only after the transaction has committed.
pub(crate) async fn create_panic_incident(
    db: &sea_orm::DatabaseConnection,
    actor_user_id: &str,
    actor_role: &str,
    trip_id: &str,
    lat: f64,
    lng: f64,
    accuracy_m: Option<f64>,
) -> Result<PanicCreateOutcome, StandardError> {
    validate_location(lat, lng, accuracy_m)?;
    let transaction = db.begin().await.map_err(database_error)?;
    let trip = trip_for_actor(&transaction, actor_user_id, actor_role, trip_id).await?;
    if panic_incidents::Entity::find()
        .filter(panic_incidents::Column::ActorUserId.eq(actor_user_id))
        .filter(panic_incidents::Column::TripId.eq(trip.id.clone()))
        .filter(panic_incidents::Column::State.is_in(["active", "acknowledged"]))
        .one(&transaction)
        .await
        .map_err(database_error)?
        .is_some()
    {
        return Err(StandardError::Conflict("ERR_PANIC_ALREADY_ACTIVE".into()));
    }
    let now = Utc::now().naive_utc();
    let incident = panic_incidents::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        trip_id: Set(Some(trip.id.clone())),
        actor_user_id: Set(actor_user_id.to_string()),
        actor_role: Set(actor_role.to_string()),
        state: Set("active".into()),
        lat: Set(lat.to_string()),
        lng: Set(lng.to_string()),
        accuracy_m: Set(accuracy_m.map(|value| value.to_string())),
        source: Set("native_app".into()),
        acknowledged_by_admin_id: Set(None),
        resolved_by_admin_id: Set(None),
        created_at: Set(now.to_string()),
        acknowledged_at: Set(None),
        resolved_at: Set(None),
    }
    .insert(&transaction)
    .await
    .map_err(database_error)?;
    panic_audit_log::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        incident_id: Set(incident.id.clone()),
        action: Set("activated".into()),
        actor_user_id: Set(Some(actor_user_id.to_string())),
        payload_json: Set(json!({ "trip_id": trip.id, "source": "native_app" }).to_string()),
        created_at: Set(now.to_string()),
    }
    .insert(&transaction)
    .await
    .map_err(database_error)?;
    let mut recipients = vec![trip.customer_id];
    if let Some(driver_id) = trip.driver_id {
        let driver = drivers::Entity::find_by_id(driver_id)
            .one(&transaction)
            .await
            .map_err(database_error)?
            .ok_or_else(|| StandardError::NotFound("driver not found".into()))?;
        recipients.push(driver.user_id);
    }
    transaction.commit().await.map_err(database_error)?;
    Ok(PanicCreateOutcome {
        incident: panic_dto(incident),
        recipients,
    })
}

/// Confirms that a trip is owned by the signed-in customer.
async fn owned_customer_trip<C: sea_orm::ConnectionTrait>(
    connection: &C,
    customer_id: &str,
    trip_id: &str,
) -> Result<trips::Model, StandardError> {
    trips::Entity::find_by_id(trip_id)
        .filter(trips::Column::CustomerId.eq(customer_id))
        .one(connection)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("trip not found".into()))
}

/// Confirms participant identity, resolving a driver id through its user id.
async fn trip_for_actor<C: sea_orm::ConnectionTrait>(
    connection: &C,
    actor_user_id: &str,
    actor_role: &str,
    trip_id: &str,
) -> Result<trips::Model, StandardError> {
    match actor_role {
        "customer" => owned_customer_trip(connection, actor_user_id, trip_id).await,
        "driver" => {
            let driver = drivers::Entity::find()
                .filter(drivers::Column::UserId.eq(actor_user_id))
                .one(connection)
                .await
                .map_err(database_error)?
                .ok_or_else(|| StandardError::NotFound("driver profile not found".into()))?;
            trips::Entity::find_by_id(trip_id)
                .filter(trips::Column::DriverId.eq(driver.id))
                .one(connection)
                .await
                .map_err(database_error)?
                .ok_or_else(|| StandardError::NotFound("trip not found".into()))
        }
        _ => Err(StandardError::Forbidden(
            "trip participant role required".into(),
        )),
    }
}

/// Validates finite latitude, longitude, and optional positive location accuracy.
fn validate_location(lat: f64, lng: f64, accuracy_m: Option<f64>) -> Result<(), StandardError> {
    if !lat.is_finite()
        || !lng.is_finite()
        || !(-90.0..=90.0).contains(&lat)
        || !(-180.0..=180.0).contains(&lng)
        || accuracy_m.is_some_and(|value| !value.is_finite() || value < 0.0)
    {
        return Err(StandardError::BadRequest("invalid panic location".into()));
    }
    Ok(())
}

/// Trims an optional comment and rejects content that exceeds the contract UI limit.
fn normalize_optional_text(
    value: Option<&str>,
    maximum_length: usize,
) -> Result<Option<String>, StandardError> {
    match value.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) if value.chars().count() > maximum_length => {
            Err(StandardError::BadRequest("comment is too long".into()))
        }
        Some(value) => Ok(Some(value.to_string())),
        None => Ok(None),
    }
}

/// Projects only contract-approved incident fields.
fn panic_dto(incident: panic_incidents::Model) -> PanicIncidentDto {
    PanicIncidentDto {
        id: incident.id,
        trip_id: incident.trip_id,
        actor_user_id: incident.actor_user_id,
        actor_role: incident.actor_role,
        state: incident.state,
        lat: incident.lat,
        lng: incident.lng,
        accuracy_m: incident.accuracy_m,
        created_at: incident.created_at,
        acknowledged_at: incident.acknowledged_at,
        resolved_at: incident.resolved_at,
    }
}

/// Converts database failures without exposing database implementation details.
fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("customer trip operational action failed: {error}"))
}
