use std::collections::HashSet;

use chrono::Utc;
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
    domain::trip_conversation_membership_and_lifecycle::{
        authorize_participant, ensure_conversation,
    },
    domain::trip_message_aes_gcm_encryption::TripMessageCipher,
    models::_entities::{auth_audit_log, trip_conversations, trip_messages},
};

const MAX_WRITE_RETRIES: usize = 3;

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

#[derive(Clone, Debug)]
pub(crate) struct TripMessageSendOutcome {
    pub message: TripMessageDto,
    pub recipients: HashSet<String>,
    pub inserted: bool,
}

pub(crate) async fn read_or_create(
    db: &DatabaseConnection,
    cipher: &TripMessageCipher,
    actor: &AuthenticatedUser,
    trip_id: &str,
) -> Result<TripConversationReadResponse, StandardError> {
    let _write_guard = crate::runtime::SQLITE_WRITE_LOCK.lock().await;
    let transaction = db.begin().await.map_err(database_error)?;
    let authorized = authorize_participant(&transaction, actor, trip_id).await?;
    let conversation = ensure_conversation(&transaction, &authorized.trip).await?;
    let messages = trip_messages::Entity::find()
        .filter(trip_messages::Column::ConversationId.eq(&conversation.id))
        .order_by_asc(trip_messages::Column::SequenceNumber)
        .all(&transaction)
        .await
        .map_err(database_error)?
        .into_iter()
        .map(|message| to_message_dto(cipher, message))
        .collect::<Result<Vec<_>, _>>()?;
    transaction.commit().await.map_err(database_error)?;
    Ok(TripConversationReadResponse {
        conversation: to_conversation_dto(conversation),
        messages,
    })
}

pub(crate) async fn send(
    db: &DatabaseConnection,
    cipher: &TripMessageCipher,
    actor: &AuthenticatedUser,
    trip_id: &str,
    request: TripMessageCreateRequest,
) -> Result<TripMessageSendOutcome, StandardError> {
    validate_message_request(&request)?;
    // Serialize message writes on SQLite's single-writer deployment so the
    // per-conversation sequence allocation and duplicate checks cannot race.
    let _write_guard = crate::runtime::SQLITE_WRITE_LOCK.lock().await;
    for attempt in 0..MAX_WRITE_RETRIES {
        match send_once(db, cipher, actor, trip_id, &request).await {
            Ok(outcome) => return Ok(outcome),
            Err(error) if attempt + 1 < MAX_WRITE_RETRIES && is_retryable_write_error(&error) => {
                tokio::task::yield_now().await;
            }
            Err(error) => return Err(error),
        }
    }
    Err(StandardError::Conflict(
        "ERR_MESSAGE_SEQUENCE_CONFLICT".into(),
    ))
}

async fn send_once(
    db: &DatabaseConnection,
    cipher: &TripMessageCipher,
    actor: &AuthenticatedUser,
    trip_id: &str,
    request: &TripMessageCreateRequest,
) -> Result<TripMessageSendOutcome, StandardError> {
    let transaction = db.begin().await.map_err(database_error)?;
    let authorized = authorize_participant(&transaction, actor, trip_id).await?;
    let conversation = ensure_conversation(&transaction, &authorized.trip).await?;
    if conversation.state != "active" {
        transaction.commit().await.map_err(database_error)?;
        return Err(StandardError::Conflict("ERR_MESSAGE_INVALID_STATE".into()));
    }
    let recipients = authorized
        .recipients
        .ok_or_else(|| StandardError::Conflict("ERR_CONVERSATION_NOT_AVAILABLE".into()))?;
    validate_parent_message_id(
        &transaction,
        &conversation.id,
        request.parent_message_id.as_deref(),
    )
    .await?;
    if let Some(existing) =
        find_by_client_message_id(&transaction, trip_id, &request.client_message_id).await?
    {
        if existing.sender_id != actor.id {
            return Err(StandardError::Conflict(
                "ERR_MESSAGE_SEQUENCE_CONFLICT".into(),
            ));
        }
        let message = to_message_dto(cipher, existing)?;
        transaction.commit().await.map_err(database_error)?;
        return Ok(TripMessageSendOutcome {
            message,
            recipients,
            inserted: false,
        });
    }
    let sequence_number = next_sequence_number(&transaction, &conversation.id).await?;
    let now = Utc::now().naive_utc();
    let message = trip_messages::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        trip_id: Set(authorized.trip.id.clone()),
        conversation_id: Set(conversation.id),
        sequence_number: Set(sequence_number),
        message_id: Set(Uuid::new_v4().to_string()),
        client_message_id: Set(Some(request.client_message_id.clone())),
        sender_id: Set(actor.id.clone()),
        sender_role: Set(actor.role.clone()),
        body_ciphertext: Set(cipher.encrypt(&request.body, request.parent_message_id.as_deref())?),
        body_sha256: Set(hex::encode(Sha256::digest(request.body.as_bytes()))),
        delivered_at: Set(None),
        read_at: Set(None),
        created_at: Set(now.to_string()),
    }
    .insert(&transaction)
    .await
    .map_err(database_error)?;
    record_message_audit(
        &transaction,
        actor,
        &authorized.trip.id,
        &message.message_id,
        now,
    )
    .await?;
    let message = to_message_dto(cipher, message)?;
    transaction.commit().await.map_err(database_error)?;
    Ok(TripMessageSendOutcome {
        message,
        recipients,
        inserted: true,
    })
}

async fn find_by_client_message_id(
    tx: &DatabaseTransaction,
    trip_id: &str,
    client_message_id: &str,
) -> Result<Option<trip_messages::Model>, StandardError> {
    trip_messages::Entity::find()
        .filter(trip_messages::Column::TripId.eq(trip_id))
        .filter(trip_messages::Column::ClientMessageId.eq(client_message_id))
        .one(tx)
        .await
        .map_err(database_error)
}

async fn next_sequence_number(
    tx: &DatabaseTransaction,
    conversation_id: &str,
) -> Result<i32, StandardError> {
    Ok(trip_messages::Entity::find()
        .filter(trip_messages::Column::ConversationId.eq(conversation_id))
        .order_by_desc(trip_messages::Column::SequenceNumber)
        .one(tx)
        .await
        .map_err(database_error)?
        .map(|message| message.sequence_number.saturating_add(1))
        .unwrap_or(1))
}

async fn record_message_audit(
    tx: &DatabaseTransaction,
    actor: &AuthenticatedUser,
    trip_id: &str,
    message_id: &str,
    created_at: chrono::NaiveDateTime,
) -> Result<(), StandardError> {
    auth_audit_log::ActiveModel {
        user_id: Set(Some(actor.id.clone())),
        action: Set("trip_message_created".into()),
        ip_address: Set(String::new()),
        user_agent: Set(String::new()),
        request_id: Set(Uuid::new_v4().to_string()),
        payload_json: Set(
            serde_json::json!({"trip_id": trip_id, "message_id": message_id}).to_string(),
        ),
        created_at: Set(created_at),
        ..Default::default()
    }
    .insert(tx)
    .await
    .map_err(database_error)?;
    Ok(())
}

fn validate_message_request(request: &TripMessageCreateRequest) -> Result<(), StandardError> {
    if request.body.trim().is_empty()
        || request.body.chars().count() > 2_000
        || request.client_message_id.trim().is_empty()
    {
        return Err(StandardError::BadRequest(
            "message body and client_message_id are required".into(),
        ));
    }
    Ok(())
}

async fn validate_parent_message_id(
    tx: &DatabaseTransaction,
    conversation_id: &str,
    parent_message_id: Option<&str>,
) -> Result<(), StandardError> {
    let Some(parent_message_id) = parent_message_id else {
        return Ok(());
    };
    let parent_exists = trip_messages::Entity::find()
        .filter(trip_messages::Column::ConversationId.eq(conversation_id))
        .filter(trip_messages::Column::MessageId.eq(parent_message_id))
        .one(tx)
        .await
        .map_err(database_error)?
        .is_some();
    if parent_exists {
        Ok(())
    } else {
        Err(StandardError::BadRequest(
            "parent_message_id must reference a message in this conversation".into(),
        ))
    }
}

fn is_retryable_write_error(error: &StandardError) -> bool {
    matches!(error, StandardError::InternalServerError(message) if ["database is locked", "database is busy", "UNIQUE constraint failed"].iter().any(|needle| message.contains(needle)))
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
fn to_message_dto(
    cipher: &TripMessageCipher,
    model: trip_messages::Model,
) -> Result<TripMessageDto, StandardError> {
    Ok(TripMessageDto {
        message_id: model.message_id,
        client_message_id: model.client_message_id,
        trip_id: model.trip_id,
        sequence_number: model.sequence_number,
        sender_id: model.sender_id,
        sender_role: model.sender_role,
        body: cipher.decrypt_body(&model.body_ciphertext)?,
        sent_at: model.created_at,
        delivered_at: model.delivered_at,
        read_at: model.read_at,
    })
}
fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("trip conversation database failure: {error}"))
}
