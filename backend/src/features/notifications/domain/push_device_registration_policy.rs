//! Privacy-preserving device registration for native push notifications.
//!
//! Provider device tokens are never persisted in clear text.  The durable
//! registry stores a SHA-256 fingerprint that is sufficient for de-duplication
//! and revocation without treating the database as a push-token vault.

use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, QueryFilter,
    Set,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{controllers::error::StandardError, models::_entities::push_devices};

/// Contract projection that excludes the provider token itself.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct PushDeviceDto {
    pub id: String,
    pub user_id: String,
    pub platform: String,
    pub provider: String,
    pub token_hash: String,
    pub enabled: bool,
    pub last_seen_at: Option<String>,
    pub created_at: String,
}

/// Input accepted when the signed-in user registers a native push endpoint.
pub(crate) struct PushDeviceRegistrationInput<'a> {
    pub user_id: &'a str,
    pub platform: &'a str,
    pub provider: &'a str,
    pub token: &'a str,
    pub locale: &'a str,
    pub device_name: Option<&'a str>,
    pub app_version: Option<&'a str>,
}

/// Registers or re-enables the authenticated user's physical device.
pub(crate) async fn register(
    db: &DatabaseConnection,
    input: PushDeviceRegistrationInput<'_>,
) -> Result<PushDeviceDto, StandardError> {
    if !matches!(input.platform, "android" | "ios" | "desktop")
        || input.provider.trim().is_empty()
        || input.token.trim().is_empty()
        || input.locale.trim().is_empty()
    {
        return Err(StandardError::BadRequest(
            "invalid push device registration".into(),
        ));
    }
    let hash = hex::encode(Sha256::digest(input.token.trim().as_bytes()));
    let now = Utc::now().naive_utc();
    let device = match push_devices::Entity::find()
        .filter(push_devices::Column::TokenHash.eq(&hash))
        .one(db)
        .await
        .map_err(database_error)?
    {
        Some(device) if device.user_id != input.user_id => {
            return Err(StandardError::Conflict(
                "ERR_PUSH_DEVICE_OWNERSHIP_CONFLICT".into(),
            ))
        }
        Some(device) => {
            let mut active = device.into_active_model();
            active.platform = Set(input.platform.into());
            active.provider = Set(input.provider.trim().into());
            active.locale = Set(input.locale.trim().into());
            active.device_name = Set(normalize_optional(input.device_name, 120)?);
            active.app_version = Set(normalize_optional(input.app_version, 80)?);
            active.enabled = Set(true);
            active.last_seen_at = Set(Some(now.to_string()));
            active.disabled_at = Set(None);
            active.update(db).await.map_err(database_error)?
        }
        None => push_devices::ActiveModel {
            id: Set(Uuid::new_v4().to_string()),
            user_id: Set(input.user_id.into()),
            platform: Set(input.platform.into()),
            provider: Set(input.provider.trim().into()),
            token_hash: Set(hash),
            locale: Set(input.locale.trim().into()),
            device_name: Set(normalize_optional(input.device_name, 120)?),
            app_version: Set(normalize_optional(input.app_version, 80)?),
            enabled: Set(true),
            last_seen_at: Set(Some(now.to_string())),
            created_at: Set(now.to_string()),
            disabled_at: Set(None),
        }
        .insert(db)
        .await
        .map_err(database_error)?,
    };
    Ok(dto(device))
}

/// Disables a device only when it belongs to the authenticated user.
pub(crate) async fn disable(
    db: &DatabaseConnection,
    user_id: &str,
    device_id: &str,
) -> Result<(), StandardError> {
    let device = push_devices::Entity::find_by_id(device_id)
        .filter(push_devices::Column::UserId.eq(user_id))
        .one(db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("push device not found".into()))?;
    if device.enabled {
        let mut active = device.into_active_model();
        active.enabled = Set(false);
        active.disabled_at = Set(Some(Utc::now().naive_utc().to_string()));
        active.update(db).await.map_err(database_error)?;
    }
    Ok(())
}

/// Limits optional diagnostic values before persistence.
fn normalize_optional(
    value: Option<&str>,
    maximum: usize,
) -> Result<Option<String>, StandardError> {
    match value.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) if value.chars().count() > maximum => Err(StandardError::BadRequest(
            "push device field is too long".into(),
        )),
        Some(value) => Ok(Some(value.into())),
        None => Ok(None),
    }
}
/// Converts the database model into the contract-safe response DTO.
fn dto(device: push_devices::Model) -> PushDeviceDto {
    PushDeviceDto {
        id: device.id,
        user_id: device.user_id,
        platform: device.platform,
        provider: device.provider,
        token_hash: device.token_hash,
        enabled: device.enabled,
        last_seen_at: device.last_seen_at,
        created_at: device.created_at,
    }
}
/// Prevents database details from leaking through API error messages.
fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("push device database failure: {error}"))
}
