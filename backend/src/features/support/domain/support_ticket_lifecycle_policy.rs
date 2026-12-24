//! Durable support-ticket lifecycle and encrypted participant messages.
//!
//! Support tickets are owned by their creator.  The initial ticket body and
//! every reply are encrypted with the existing server-side conversation key,
//! while transport handlers expose only decrypted, authorized projections.

use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait,
    IntoActiveModel, PaginatorTrait, QueryFilter, QueryOrder, Set, TransactionTrait,
};
use serde::Serialize;
use uuid::Uuid;

use crate::{
    controllers::error::StandardError,
    domain::trip_message_aes_gcm_encryption::TripMessageCipher,
    models::_entities::{drivers, support_messages, support_tickets, trips},
};

/// Contract projection that deliberately excludes internal message fields.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SupportTicketDto {
    pub id: String,
    pub state: String,
    pub subject: String,
    pub category: String,
    pub priority: String,
    pub created_by_user_id: String,
    pub trip_id: Option<String>,
    pub dispute_ticket_id: Option<String>,
    pub assigned_agent_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub resolved_at: Option<String>,
    pub closed_at: Option<String>,
}

/// Contract projection for an externally visible support message.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SupportTicketMessageDto {
    pub message_id: String,
    pub ticket_id: String,
    pub sequence_number: i32,
    pub sender_user_id: String,
    pub sender_role: String,
    pub body: String,
    pub sent_at: String,
    pub created_at: String,
    pub client_message_id: Option<String>,
    pub parent_message_id: Option<String>,
}

/// Input owned by the transport layer for a new support ticket and its body.
pub(crate) struct SupportTicketCreateInput<'a> {
    pub actor_id: &'a str,
    pub actor_role: &'a str,
    pub subject: &'a str,
    pub category: &'a str,
    pub priority: &'a str,
    pub body: &'a str,
    pub trip_id: Option<&'a str>,
    pub client_request_id: Option<&'a str>,
}

/// Input owned by the transport layer for a creator support-message reply.
pub(crate) struct SupportTicketReplyInput<'a> {
    pub actor_id: &'a str,
    pub actor_role: &'a str,
    pub ticket_id: &'a str,
    pub body: &'a str,
    pub client_message_id: &'a str,
    pub parent_message_id: Option<&'a str>,
}

/// Creates a ticket and the mandatory initial customer or driver message.
pub(crate) async fn create_ticket(
    db: &DatabaseConnection,
    cipher: &TripMessageCipher,
    input: SupportTicketCreateInput<'_>,
) -> Result<SupportTicketDto, StandardError> {
    validate_ticket_input(input.subject, input.category, input.priority, input.body)?;
    let transaction = db.begin().await.map_err(database_error)?;
    if let Some(existing) = input
        .client_request_id
        .and_then(|value| (!value.trim().is_empty()).then_some(value))
    {
        if let Some(message) = support_messages::Entity::find()
            .filter(support_messages::Column::SenderUserId.eq(input.actor_id))
            .filter(support_messages::Column::ClientMessageId.eq(existing))
            .one(&transaction)
            .await
            .map_err(database_error)?
        {
            let ticket = support_tickets::Entity::find_by_id(message.ticket_id)
                .one(&transaction)
                .await
                .map_err(database_error)?
                .ok_or_else(|| StandardError::NotFound("support ticket not found".into()))?;
            transaction.commit().await.map_err(database_error)?;
            return Ok(ticket_dto(ticket));
        }
    }
    if let Some(trip_id) = input.trip_id {
        validate_trip_membership(&transaction, input.actor_id, input.actor_role, trip_id).await?;
    }
    let now = Utc::now().naive_utc();
    let ticket = support_tickets::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        created_by_user_id: Set(input.actor_id.into()),
        trip_id: Set(input.trip_id.map(str::to_string)),
        dispute_ticket_id: Set(None),
        state: Set("open".into()),
        subject: Set(input.subject.trim().into()),
        category: Set(input.category.trim().into()),
        priority: Set(input.priority.into()),
        assigned_agent_id: Set(None),
        reopened_count: Set(0),
        created_at: Set(now.to_string()),
        updated_at: Set(now.to_string()),
        resolved_at: Set(None),
        closed_at: Set(None),
    }
    .insert(&transaction)
    .await
    .map_err(database_error)?;
    support_messages::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        ticket_id: Set(ticket.id.clone()),
        message_id: Set(Uuid::new_v4().to_string()),
        client_message_id: Set(input.client_request_id.map(str::to_string)),
        parent_message_id: Set(None),
        sender_user_id: Set(input.actor_id.into()),
        sender_role: Set(input.actor_role.into()),
        body_ciphertext: Set(cipher.encrypt(input.body.trim(), None)?),
        sequence_number: Set(1),
        internal_note: Set(false),
        created_at: Set(now.to_string()),
    }
    .insert(&transaction)
    .await
    .map_err(database_error)?;
    transaction.commit().await.map_err(database_error)?;
    Ok(ticket_dto(ticket))
}

/// Lists every ticket directly owned by the actor, newest first.
pub(crate) async fn list_owned_tickets(
    db: &DatabaseConnection,
    actor_id: &str,
) -> Result<Vec<SupportTicketDto>, StandardError> {
    Ok(support_tickets::Entity::find()
        .filter(support_tickets::Column::CreatedByUserId.eq(actor_id))
        .order_by_desc(support_tickets::Column::UpdatedAt)
        .all(db)
        .await
        .map_err(database_error)?
        .into_iter()
        .map(ticket_dto)
        .collect())
}

/// Reads a ticket only when it is owned by the authenticated customer or driver.
pub(crate) async fn owned_ticket<C: ConnectionTrait>(
    db: &C,
    actor_id: &str,
    ticket_id: &str,
) -> Result<support_tickets::Model, StandardError> {
    support_tickets::Entity::find_by_id(ticket_id)
        .filter(support_tickets::Column::CreatedByUserId.eq(actor_id))
        .one(db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("support ticket not found".into()))
}

/// Reads and decrypts non-internal messages from an owned ticket.
pub(crate) async fn list_owned_messages(
    db: &DatabaseConnection,
    cipher: &TripMessageCipher,
    actor_id: &str,
    ticket_id: &str,
) -> Result<Vec<SupportTicketMessageDto>, StandardError> {
    owned_ticket(db, actor_id, ticket_id).await?;
    support_messages::Entity::find()
        .filter(support_messages::Column::TicketId.eq(ticket_id))
        .filter(support_messages::Column::InternalNote.eq(false))
        .order_by_asc(support_messages::Column::SequenceNumber)
        .all(db)
        .await
        .map_err(database_error)?
        .into_iter()
        .map(|message| message_dto(cipher, message))
        .collect()
}

/// Appends an idempotent creator reply while the ticket remains customer-open.
pub(crate) async fn reply(
    db: &DatabaseConnection,
    cipher: &TripMessageCipher,
    input: SupportTicketReplyInput<'_>,
) -> Result<SupportTicketMessageDto, StandardError> {
    if input.body.trim().is_empty()
        || input.client_message_id.trim().is_empty()
        || input.body.chars().count() > 4_000
    {
        return Err(StandardError::BadRequest(
            "message body and client_message_id are required".into(),
        ));
    }
    let transaction = db.begin().await.map_err(database_error)?;
    let ticket = owned_ticket(&transaction, input.actor_id, input.ticket_id).await?;
    if matches!(ticket.state.as_str(), "resolved" | "closed") {
        return Err(StandardError::Conflict(
            "ERR_SUPPORT_TICKET_INVALID_STATE".into(),
        ));
    }
    if let Some(existing) = support_messages::Entity::find()
        .filter(support_messages::Column::TicketId.eq(input.ticket_id))
        .filter(support_messages::Column::ClientMessageId.eq(input.client_message_id))
        .one(&transaction)
        .await
        .map_err(database_error)?
    {
        if existing.sender_user_id != input.actor_id {
            return Err(StandardError::Conflict(
                "ERR_SUPPORT_TICKET_INVALID_STATE".into(),
            ));
        }
        let dto = message_dto(cipher, existing)?;
        transaction.commit().await.map_err(database_error)?;
        return Ok(dto);
    }
    // Sequence is monotonic per ticket. UNIQUE(ticket_id, sequence_number) guards races;
    // on conflict we retry once with MAX+1 to avoid O(n²) count race.
    for attempt in 0..3 {
        let sequence_number = support_messages::Entity::find()
            .filter(support_messages::Column::TicketId.eq(input.ticket_id))
            .count(&transaction)
            .await
            .map_err(database_error)? as i32
            + 1
            + attempt;
        let now = Utc::now().naive_utc();
        let message = support_messages::ActiveModel {
            id: Set(Uuid::new_v4().to_string()),
            ticket_id: Set(ticket.id.clone()),
            message_id: Set(Uuid::new_v4().to_string()),
            client_message_id: Set(Some(input.client_message_id.trim().into())),
            parent_message_id: Set(input.parent_message_id.map(str::to_string)),
            sender_user_id: Set(input.actor_id.into()),
            sender_role: Set(input.actor_role.into()),
            body_ciphertext: Set(cipher.encrypt(input.body.trim(), input.parent_message_id)?),
            sequence_number: Set(sequence_number),
            internal_note: Set(false),
            created_at: Set(now.to_string()),
        };
        match message.insert(&transaction).await {
            Ok(inserted) => {
                let mut active = ticket.into_active_model();
                active.updated_at = Set(now.to_string());
                active.update(&transaction).await.map_err(database_error)?;
                let dto = message_dto(cipher, inserted)?;
                transaction.commit().await.map_err(database_error)?;
                return Ok(dto);
            }
            Err(err) if is_unique_violation(&err) && attempt < 2 => continue,
            Err(err) => return Err(database_error(err)),
        }
    }
    Err(StandardError::Conflict(
        "ERR_SUPPORT_TICKET_INVALID_STATE".into(),
    ))
}

/// Reopens a resolved ticket for its creator; closed tickets remain terminal.
pub(crate) async fn reopen(
    db: &DatabaseConnection,
    actor_id: &str,
    ticket_id: &str,
) -> Result<SupportTicketDto, StandardError> {
    let transaction = db.begin().await.map_err(database_error)?;
    let ticket = owned_ticket(&transaction, actor_id, ticket_id).await?;
    if ticket.state == "open" || ticket.state == "reopened" {
        transaction.commit().await.map_err(database_error)?;
        return Ok(ticket_dto(ticket));
    }
    if ticket.state != "resolved" {
        return Err(StandardError::Conflict(
            "ERR_SUPPORT_TICKET_INVALID_STATE".into(),
        ));
    }
    let now = Utc::now().naive_utc();
    let mut active = ticket.into_active_model();
    active.state = Set("reopened".into());
    active.reopened_count = Set(active.reopened_count.take().unwrap_or(0) + 1);
    active.resolved_at = Set(None);
    active.updated_at = Set(now.to_string());
    let ticket = active.update(&transaction).await.map_err(database_error)?;
    transaction.commit().await.map_err(database_error)?;
    Ok(ticket_dto(ticket))
}

/// Validates input bounds and the fixed priority vocabulary from the contract.
fn validate_ticket_input(
    subject: &str,
    category: &str,
    priority: &str,
    body: &str,
) -> Result<(), StandardError> {
    if subject.trim().is_empty()
        || subject.chars().count() > 200
        || category.trim().is_empty()
        || body.trim().is_empty()
        || body.chars().count() > 4_000
        || !matches!(priority, "low" | "normal" | "high" | "urgent")
    {
        return Err(StandardError::BadRequest(
            "invalid support ticket fields".into(),
        ));
    }
    Ok(())
}

/// Validates the optional trip link without allowing cross-account discovery.
async fn validate_trip_membership<C: ConnectionTrait>(
    connection: &C,
    actor_id: &str,
    actor_role: &str,
    trip_id: &str,
) -> Result<(), StandardError> {
    let owned = match actor_role {
        "customer" => trips::Entity::find_by_id(trip_id)
            .filter(trips::Column::CustomerId.eq(actor_id))
            .one(connection)
            .await
            .map_err(database_error)?
            .is_some(),
        "driver" => {
            let driver = drivers::Entity::find()
                .filter(drivers::Column::UserId.eq(actor_id))
                .one(connection)
                .await
                .map_err(database_error)?;
            match driver {
                Some(driver) => trips::Entity::find_by_id(trip_id)
                    .filter(trips::Column::DriverId.eq(driver.id))
                    .one(connection)
                    .await
                    .map_err(database_error)?
                    .is_some(),
                None => false,
            }
        }
        _ => false,
    };
    if owned {
        Ok(())
    } else {
        Err(StandardError::NotFound("trip not found".into()))
    }
}

/// Converts a durable ticket to its wire shape.
pub(crate) fn ticket_dto(ticket: support_tickets::Model) -> SupportTicketDto {
    SupportTicketDto {
        id: ticket.id,
        state: ticket.state,
        subject: ticket.subject,
        category: ticket.category,
        priority: ticket.priority,
        created_by_user_id: ticket.created_by_user_id,
        trip_id: ticket.trip_id,
        dispute_ticket_id: ticket.dispute_ticket_id,
        assigned_agent_id: ticket.assigned_agent_id,
        created_at: ticket.created_at,
        updated_at: ticket.updated_at,
        resolved_at: ticket.resolved_at,
        closed_at: ticket.closed_at,
    }
}

/// Decrypts a support message only after authorization was verified by the caller.
fn message_dto(
    cipher: &TripMessageCipher,
    message: support_messages::Model,
) -> Result<SupportTicketMessageDto, StandardError> {
    Ok(SupportTicketMessageDto {
        message_id: message.message_id,
        ticket_id: message.ticket_id,
        sequence_number: message.sequence_number,
        sender_user_id: message.sender_user_id,
        sender_role: message.sender_role,
        body: cipher.decrypt_body(&message.body_ciphertext)?,
        sent_at: message.created_at.clone(),
        created_at: message.created_at,
        client_message_id: message.client_message_id,
        parent_message_id: message.parent_message_id,
    })
}

fn is_unique_violation(err: &sea_orm::DbErr) -> bool {
    format!("{err}").contains("UNIQUE constraint failed")
}

/// Hides database implementation details from the contract surface.
fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("support ticket database failure: {error}"))
}
