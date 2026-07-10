use std::collections::HashSet;

use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit, Nonce};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::{Duration, Utc};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, DatabaseTransaction, EntityTrait,
    QueryFilter, QueryOrder, Set, TransactionTrait,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    controllers::{
        auth::authentication_security_and_password_recovery::AuthenticatedUser,
        error::StandardError,
    },
    models::_entities::{
        auth_audit_log, drivers, system_settings, trip_conversations, trip_messages, trips,
    },
};

#[derive(Debug, serde::Deserialize)]
pub struct TripMessageCreateRequest {
    pub body: String,
    pub client_message_id: String,
    pub parent_message_id: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TripConversationDto {
    pub id: String,
    pub trip_id: String,
    pub state: String,
    pub frozen_at: Option<String>,
    pub retention_until: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct TripMessageDto {
    pub message_id: String,
    pub client_message_id: Option<String>,
    pub trip_id: String,
    pub sequence_number: i32,
    pub sender_id: String,
    pub sender_role: String,
    pub body: String,
    pub sent_at: String,
    pub delivered_at: Option<String>,
    pub read_at: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TripConversationReadResponse {
    pub conversation: TripConversationDto,
    pub messages: Vec<TripMessageDto>,
}

pub(crate) async fn read_or_create(
    db: &DatabaseConnection,
    actor: &AuthenticatedUser,
    trip_id: &str,
) -> Result<TripConversationReadResponse, StandardError> {
    let transaction = db.begin().await.map_err(database_error)?;
    let trip = authorize_participant(&transaction, actor, trip_id).await?;
    let conversation = ensure_conversation(&transaction, &trip).await?;
    let messages = trip_messages::Entity::find()
        .filter(trip_messages::Column::ConversationId.eq(&conversation.id))
        .order_by_asc(trip_messages::Column::SequenceNumber)
        .all(&transaction)
        .await
        .map_err(database_error)?
        .into_iter()
        .map(to_message_dto)
        .collect::<Result<Vec<_>, _>>()?;
    transaction.commit().await.map_err(database_error)?;
    Ok(TripConversationReadResponse {
        conversation: to_conversation_dto(conversation),
        messages,
    })
}

pub(crate) async fn send(
    db: &DatabaseConnection,
    actor: &AuthenticatedUser,
    trip_id: &str,
    request: TripMessageCreateRequest,
) -> Result<TripMessageDto, StandardError> {
    if request.body.trim().is_empty()
        || request.body.chars().count() > 2_000
        || request.client_message_id.trim().is_empty()
    {
        return Err(StandardError::BadRequest(
            "message body and client_message_id are required".into(),
        ));
    }
    let transaction = db.begin().await.map_err(database_error)?;
    let trip = authorize_participant(&transaction, actor, trip_id).await?;
    let conversation = ensure_conversation(&transaction, &trip).await?;
    if conversation.state != "active" {
        return Err(StandardError::Conflict("ERR_MESSAGE_INVALID_STATE".into()));
    }
    if let Some(existing) = trip_messages::Entity::find()
        .filter(trip_messages::Column::TripId.eq(trip_id))
        .filter(trip_messages::Column::ClientMessageId.eq(&request.client_message_id))
        .one(&transaction)
        .await
        .map_err(database_error)?
    {
        let response = to_message_dto(existing)?;
        transaction.commit().await.map_err(database_error)?;
        return Ok(response);
    }
    let next_sequence = trip_messages::Entity::find()
        .filter(trip_messages::Column::ConversationId.eq(&conversation.id))
        .order_by_desc(trip_messages::Column::SequenceNumber)
        .one(&transaction)
        .await
        .map_err(database_error)?
        .map(|message| message.sequence_number.saturating_add(1))
        .unwrap_or(1);
    let now = Utc::now().naive_utc();
    let message_id = Uuid::new_v4().to_string();
    let encrypted = encrypt_message(&request.body)?;
    let digest = hex::encode(Sha256::digest(request.body.as_bytes()));
    let message = trip_messages::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        trip_id: Set(trip.id.clone()),
        conversation_id: Set(conversation.id.clone()),
        sequence_number: Set(next_sequence),
        message_id: Set(message_id),
        client_message_id: Set(Some(request.client_message_id)),
        sender_id: Set(actor.id.clone()),
        sender_role: Set(actor.role.clone()),
        body_ciphertext: Set(encrypted),
        body_sha256: Set(digest),
        delivered_at: Set(None),
        read_at: Set(None),
        created_at: Set(now.to_string()),
    }
    .insert(&transaction)
    .await
    .map_err(database_error)?;
    auth_audit_log::ActiveModel {
        user_id: Set(Some(actor.id.clone())),
        action: Set("trip_message_created".into()),
        ip_address: Set(String::new()),
        user_agent: Set(String::new()),
        request_id: Set(Uuid::new_v4().to_string()),
        payload_json: Set(
            serde_json::json!({"trip_id": trip.id, "message_id": message.message_id}).to_string(),
        ),
        created_at: Set(now),
        ..Default::default()
    }
    .insert(&transaction)
    .await
    .map_err(database_error)?;
    let response = to_message_dto(message)?;
    transaction.commit().await.map_err(database_error)?;
    Ok(response)
}

#[allow(dead_code)] // Invoked by the trip lifecycle when that phase lands.
pub(crate) async fn freeze_for_trip_end(
    db: &DatabaseConnection,
    trip_id: &str,
) -> Result<(), StandardError> {
    let Some(conversation) = trip_conversations::Entity::find()
        .filter(trip_conversations::Column::TripId.eq(trip_id))
        .one(db)
        .await
        .map_err(database_error)?
    else {
        return Ok(());
    };
    if conversation.state != "active" {
        return Ok(());
    }
    let retention_days = system_settings::Entity::find_by_id("conversation_retention_days")
        .one(db)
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
    active.update(db).await.map_err(database_error)?;
    Ok(())
}

pub(crate) async fn participant_user_ids(
    db: &DatabaseConnection,
    trip_id: &str,
) -> Result<HashSet<String>, StandardError> {
    let trip = trips::Entity::find_by_id(trip_id)
        .one(db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("trip not found".into()))?;
    let driver_id = trip
        .driver_id
        .ok_or_else(|| StandardError::Conflict("ERR_CONVERSATION_NOT_AVAILABLE".into()))?;
    let driver = drivers::Entity::find_by_id(driver_id)
        .one(db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::Conflict("ERR_CONVERSATION_NOT_AVAILABLE".into()))?;
    Ok([trip.customer_id, driver.user_id].into_iter().collect())
}

async fn authorize_participant(
    tx: &DatabaseTransaction,
    actor: &AuthenticatedUser,
    trip_id: &str,
) -> Result<trips::Model, StandardError> {
    let trip = trips::Entity::find_by_id(trip_id)
        .one(tx)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("trip not found".into()))?;
    let is_customer = actor.role == "customer" && trip.customer_id == actor.id;
    let is_driver = if actor.role == "driver" {
        drivers::Entity::find()
            .filter(drivers::Column::UserId.eq(&actor.id))
            .one(tx)
            .await
            .map_err(database_error)?
            .is_some_and(|driver| trip.driver_id.as_deref() == Some(driver.id.as_str()))
    } else {
        false
    };
    if !is_customer && !is_driver {
        return Err(StandardError::Forbidden(
            "ERR_CONVERSATION_FORBIDDEN".into(),
        ));
    }
    Ok(trip)
}

async fn ensure_conversation(
    tx: &DatabaseTransaction,
    trip: &trips::Model,
) -> Result<trip_conversations::Model, StandardError> {
    if let Some(conversation) = trip_conversations::Entity::find()
        .filter(trip_conversations::Column::TripId.eq(&trip.id))
        .one(tx)
        .await
        .map_err(database_error)?
    {
        return Ok(conversation);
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

fn to_conversation_dto(model: trip_conversations::Model) -> TripConversationDto {
    TripConversationDto {
        id: model.id,
        trip_id: model.trip_id,
        state: model.state,
        frozen_at: model.frozen_at,
        retention_until: model.retention_until,
        created_at: model.created_at,
        updated_at: model.updated_at,
    }
}
fn to_message_dto(model: trip_messages::Model) -> Result<TripMessageDto, StandardError> {
    Ok(TripMessageDto {
        message_id: model.message_id,
        client_message_id: model.client_message_id,
        trip_id: model.trip_id,
        sequence_number: model.sequence_number,
        sender_id: model.sender_id,
        sender_role: model.sender_role,
        body: decrypt_message(&model.body_ciphertext)?,
        sent_at: model.created_at,
        delivered_at: model.delivered_at,
        read_at: model.read_at,
    })
}
fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("trip conversation database failure: {error}"))
}

fn chat_cipher() -> Result<Aes256Gcm, StandardError> {
    let encoded = std::env::var("CHAT_ENCRYPTION_KEY").map_err(|_| {
        StandardError::InternalServerError("CHAT_ENCRYPTION_KEY is required".into())
    })?;
    let key = URL_SAFE_NO_PAD.decode(encoded).map_err(|_| {
        StandardError::InternalServerError("CHAT_ENCRYPTION_KEY must be base64url encoded".into())
    })?;
    Aes256Gcm::new_from_slice(&key).map_err(|_| {
        StandardError::InternalServerError("CHAT_ENCRYPTION_KEY must decode to 32 bytes".into())
    })
}
fn encrypt_message(body: &str) -> Result<String, StandardError> {
    let cipher = chat_cipher()?;
    let nonce_source = Uuid::new_v4();
    let nonce = &nonce_source.as_bytes()[..12];
    let encrypted = cipher
        .encrypt(Nonce::from_slice(nonce), body.as_bytes())
        .map_err(|_| StandardError::InternalServerError("encrypt trip message".into()))?;
    Ok(format!(
        "v1.{}.{}",
        URL_SAFE_NO_PAD.encode(nonce),
        URL_SAFE_NO_PAD.encode(encrypted)
    ))
}
fn decrypt_message(value: &str) -> Result<String, StandardError> {
    let mut pieces = value.split('.');
    let (Some("v1"), Some(nonce), Some(ciphertext), None) =
        (pieces.next(), pieces.next(), pieces.next(), pieces.next())
    else {
        return Err(StandardError::InternalServerError(
            "unsupported trip message ciphertext".into(),
        ));
    };
    let nonce = URL_SAFE_NO_PAD
        .decode(nonce)
        .map_err(|_| StandardError::InternalServerError("invalid trip message nonce".into()))?;
    let ciphertext = URL_SAFE_NO_PAD.decode(ciphertext).map_err(|_| {
        StandardError::InternalServerError("invalid trip message ciphertext".into())
    })?;
    let cleartext = chat_cipher()?
        .decrypt(Nonce::from_slice(&nonce), ciphertext.as_ref())
        .map_err(|_| StandardError::InternalServerError("decrypt trip message".into()))?;
    String::from_utf8(cleartext)
        .map_err(|_| StandardError::InternalServerError("trip message is not utf-8".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypted_message_never_contains_plaintext_and_roundtrips() {
        std::env::set_var("CHAT_ENCRYPTION_KEY", URL_SAFE_NO_PAD.encode([42_u8; 32]));
        let ciphertext = encrypt_message("private trip message").expect("encrypt");
        assert!(!ciphertext.contains("private trip message"));
        assert_eq!(
            decrypt_message(&ciphertext).expect("decrypt"),
            "private trip message"
        );
    }
}
