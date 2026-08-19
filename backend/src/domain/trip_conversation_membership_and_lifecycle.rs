use std::collections::HashSet;

use chrono::{Duration, Utc};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, DatabaseTransaction, EntityTrait,
    QueryFilter, Set, TransactionTrait,
};
use uuid::Uuid;

use crate::{
    controllers::{
        auth::authentication_security_and_password_recovery::AuthenticatedUser,
        error::StandardError,
    },
    models::_entities::{drivers, system_settings, trip_conversations, trips},
};

pub(crate) struct AuthorizedTrip {
    pub(crate) trip: trips::Model,
    pub(crate) recipients: Option<HashSet<String>>,
}

pub(crate) async fn authorize_participant(
    tx: &DatabaseTransaction,
    actor: &AuthenticatedUser,
    trip_id: &str,
) -> Result<AuthorizedTrip, StandardError> {
    let trip = trips::Entity::find_by_id(trip_id)
        .one(tx)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("trip not found".into()))?;
    let driver = match &trip.driver_id {
        Some(driver_id) => drivers::Entity::find_by_id(driver_id)
            .one(tx)
            .await
            .map_err(database_error)?,
        None => None,
    };
    let is_customer = actor.role == "customer" && trip.customer_id == actor.id;
    let is_driver = actor.role == "driver"
        && driver
            .as_ref()
            .is_some_and(|driver| driver.user_id == actor.id);
    if !is_customer && !is_driver {
        return Err(StandardError::ForbiddenCode(
            "ERR_CONVERSATION_FORBIDDEN".into(),
        ));
    }
    let recipients = driver.map(|driver| {
        [trip.customer_id.clone(), driver.user_id]
            .into_iter()
            .collect()
    });
    Ok(AuthorizedTrip { trip, recipients })
}

pub(crate) async fn ensure_conversation(
    tx: &DatabaseTransaction,
    trip: &trips::Model,
) -> Result<trip_conversations::Model, StandardError> {
    if let Some(conversation) = trip_conversations::Entity::find()
        .filter(trip_conversations::Column::TripId.eq(&trip.id))
        .one(tx)
        .await
        .map_err(database_error)?
    {
        return if conversation.state == "active" && is_terminal_trip_state(&trip.trip_state) {
            freeze_conversation(tx, conversation).await
        } else {
            Ok(conversation)
        };
    }
    if !matches!(
        trip.trip_state.as_str(),
        "driver_assigned" | "arrived" | "in_progress"
    ) || trip.driver_id.is_none()
    {
        return Err(StandardError::Conflict(
            "ERR_CONVERSATION_NOT_AVAILABLE".into(),
        ));
    }
    let now = Utc::now().naive_utc().to_string();
    trip_conversations::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        trip_id: Set(trip.id.clone()),
        state: Set("active".into()),
        frozen_at: Set(None),
        retention_until: Set(None),
        created_at: Set(now.clone()),
        updated_at: Set(now),
    }
    .insert(tx)
    .await
    .map_err(database_error)
}

/// Freeze the conversation belonging to a terminal trip inside the caller's
/// transaction and return the durable row for post-commit event payloads.
pub(crate) async fn freeze_trip_conversation(
    tx: &DatabaseTransaction,
    trip: &trips::Model,
) -> Result<Option<trip_conversations::Model>, StandardError> {
    let Some(conversation) = trip_conversations::Entity::find()
        .filter(trip_conversations::Column::TripId.eq(&trip.id))
        .one(tx)
        .await
        .map_err(database_error)?
    else {
        return Ok(None);
    };
    if conversation.state != "active" {
        return Ok(Some(conversation));
    }
    Ok(Some(freeze_conversation(tx, conversation).await?))
}

#[allow(dead_code)] // The trip lifecycle calls this when its controller lands.
pub(crate) async fn freeze_for_trip_end(
    db: &DatabaseConnection,
    trip_id: &str,
) -> Result<(), StandardError> {
    let transaction = db.begin().await.map_err(database_error)?;
    let trip = trips::Entity::find_by_id(trip_id)
        .one(&transaction)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("trip not found".into()))?;
    freeze_trip_conversation(&transaction, &trip).await?;
    transaction.commit().await.map_err(database_error)
}

async fn freeze_conversation(
    tx: &DatabaseTransaction,
    conversation: trip_conversations::Model,
) -> Result<trip_conversations::Model, StandardError> {
    if conversation.state != "active" {
        return Ok(conversation);
    }
    let retention_days = system_settings::Entity::find_by_id("conversation_retention_days")
        .one(tx)
        .await
        .map_err(database_error)?
        .and_then(|setting| serde_json::from_str::<i64>(&setting.value_json).ok())
        .filter(|days| *days > 0)
        .unwrap_or(30);
    let now = Utc::now().naive_utc();
    let mut active: trip_conversations::ActiveModel = conversation.into();
    active.state = Set("frozen".into());
    active.frozen_at = Set(Some(now.to_string()));
    active.retention_until = Set(Some((now + Duration::days(retention_days)).to_string()));
    active.updated_at = Set(now.to_string());
    active.update(tx).await.map_err(database_error)
}

fn is_terminal_trip_state(state: &str) -> bool {
    matches!(state, "completed" | "cancelled" | "rated")
}

fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("trip conversation database failure: {error}"))
}
