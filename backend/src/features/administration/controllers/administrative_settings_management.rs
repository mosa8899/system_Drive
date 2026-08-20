//! Administrative settings endpoints, secret redaction, and durable audit writes.

use std::collections::HashMap;

use axum::{extract::State, http::HeaderMap, response::IntoResponse, Json};
use chrono::Utc;
use loco_rs::app::AppContext;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, QueryFilter,
    QueryOrder, Set, TransactionTrait,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    controllers::{
        auth::authentication_security_and_password_recovery as authorization, error::StandardError,
    },
    models::_entities::{break_policies, setting_audit_log, system_settings},
    runtime::RuntimeState,
};

const MANAGE_SETTINGS: i64 = 32;
const SECRET_MASK_LITERAL: &str = "********";
const SECRET_FINGERPRINT_CHARS: usize = 8;

#[derive(Debug, Deserialize)]
pub struct AdminSettingsPatchRequest {
    pub key: String,
    pub value_json: Value,
    pub value_type: String,
    pub is_secret: bool,
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct AdminSettingsItem {
    pub key: String,
    pub value_type: String,
    pub is_secret: bool,
    pub masked_value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    pub updated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_by_admin_id: Option<String>,
}

#[derive(Debug, Serialize)]
struct ApiEnvelope<T> {
    data: T,
    request_id: String,
}

fn envelope<T>(data: T) -> ApiEnvelope<T> {
    ApiEnvelope {
        data,
        request_id: Uuid::new_v4().to_string(),
    }
}

fn fingerprint(value_json: &str) -> String {
    hex::encode(Sha256::digest(value_json.as_bytes()))[..SECRET_FINGERPRINT_CHARS].to_string()
}

fn setting_dto(setting: system_settings::Model) -> AdminSettingsItem {
    let fingerprint = setting.is_secret.then(|| fingerprint(&setting.value_json));
    AdminSettingsItem {
        key: setting.key,
        value_type: setting.value_type,
        is_secret: setting.is_secret,
        masked_value: if fingerprint.is_some() {
            SECRET_MASK_LITERAL.into()
        } else {
            setting.value_json
        },
        fingerprint,
        updated_at: setting.updated_at.to_string(),
        updated_by_admin_id: setting.updated_by_admin_id,
    }
}

fn require_reason(reason: &str) -> Result<(), StandardError> {
    if reason.trim().is_empty() {
        return Err(StandardError::BadRequest(
            "a non-empty reason is required".into(),
        ));
    }
    Ok(())
}

pub(crate) async fn sync_runtime_settings(ctx: &AppContext) -> Result<(), StandardError> {
    let settings: HashMap<_, _> = system_settings::Entity::find()
        .all(&ctx.db)
        .await
        .map_err(|error| {
            StandardError::InternalServerError(format!("load settings cache: {error}"))
        })?
        .into_iter()
        .map(|setting| (setting.key, setting.value_json))
        .collect();
    let active_policies = break_policies::Entity::find()
        .filter(break_policies::Column::Status.eq("active"))
        .all(&ctx.db)
        .await
        .map_err(|error| {
            StandardError::InternalServerError(format!("load break-policy cache: {error}"))
        })?;

    if let Some(runtime) = ctx
        .shared_store
        .get_ref::<RuntimeState>()
        .map(|state| (*state).clone())
    {
        runtime
            .replace_settings_and_break_policies(settings, active_policies)
            .await;
    }
    Ok(())
}

async fn patch_setting(
    db: &DatabaseConnection,
    admin_id: &str,
    body: AdminSettingsPatchRequest,
) -> Result<system_settings::Model, StandardError> {
    if body.key.trim().is_empty() || body.value_type.trim().is_empty() {
        return Err(StandardError::BadRequest(
            "setting key and value type are required".into(),
        ));
    }
    require_reason(&body.reason)?;

    let transaction = db.begin().await.map_err(|error| {
        StandardError::InternalServerError(format!("begin settings transaction: {error}"))
    })?;
    let existing = system_settings::Entity::find_by_id(&body.key)
        .one(&transaction)
        .await
        .map_err(|error| StandardError::InternalServerError(format!("load setting: {error}")))?;
    let value_json = body.value_json.to_string();
    let previous_value = existing
        .as_ref()
        .map(|setting| setting.value_json.clone())
        .unwrap_or_else(|| "{}".into());
    let should_mask_audit =
        body.is_secret || existing.as_ref().is_some_and(|setting| setting.is_secret);
    let now = Utc::now().naive_utc();
    let setting = if let Some(existing) = existing {
        let mut active = existing.into_active_model();
        active.value_json = Set(value_json.clone());
        active.value_type = Set(body.value_type.clone());
        active.is_secret = Set(body.is_secret);
        active.updated_by_admin_id = Set(Some(admin_id.to_string()));
        active.updated_at = Set(now);
        active.reason = Set(body.reason.clone());
        active.update(&transaction).await
    } else {
        system_settings::ActiveModel {
            key: Set(body.key.clone()),
            value_json: Set(value_json.clone()),
            value_type: Set(body.value_type.clone()),
            is_secret: Set(body.is_secret),
            updated_by_admin_id: Set(Some(admin_id.to_string())),
            updated_at: Set(now),
            reason: Set(body.reason.clone()),
        }
        .insert(&transaction)
        .await
    }
    .map_err(|error| StandardError::InternalServerError(format!("write setting: {error}")))?;

    setting_audit_log::ActiveModel {
        setting_key: Set(setting.key.clone()),
        old_value_json: Set(if should_mask_audit {
            SECRET_MASK_LITERAL.into()
        } else {
            previous_value
        }),
        new_value_json: Set(if should_mask_audit {
            SECRET_MASK_LITERAL.into()
        } else {
            value_json
        }),
        admin_id: Set(Some(admin_id.to_string())),
        reason: Set(body.reason),
        created_at: Set(now),
        ..Default::default()
    }
    .insert(&transaction)
    .await
    .map_err(|error| {
        StandardError::InternalServerError(format!("audit setting change: {error}"))
    })?;
    transaction.commit().await.map_err(|error| {
        StandardError::InternalServerError(format!("commit settings transaction: {error}"))
    })?;
    Ok(setting)
}

pub async fn list_settings(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    authorization::require_admin_permission(&ctx, &headers, MANAGE_SETTINGS).await?;
    let settings = system_settings::Entity::find()
        .order_by_asc(system_settings::Column::Key)
        .all(&ctx.db)
        .await
        .map_err(|error| StandardError::InternalServerError(format!("list settings: {error}")))?;
    Ok(Json(envelope(
        settings.into_iter().map(setting_dto).collect::<Vec<_>>(),
    )))
}

pub async fn patch_settings(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<AdminSettingsPatchRequest>,
) -> Result<impl IntoResponse, StandardError> {
    let admin = authorization::require_admin_permission(&ctx, &headers, MANAGE_SETTINGS).await?;
    let setting = patch_setting(&ctx.db, &admin.id, body).await?;
    sync_runtime_settings(&ctx).await?;
    Ok(Json(envelope(setting_dto(setting))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm::{Database, EntityTrait};
    use sea_orm_migration::{MigratorTrait, SchemaManager};
    use system_drive_migration::Migrator;

    #[test]
    fn secret_setting_projection_masks_the_raw_value() {
        let now = Utc::now().naive_utc();
        let dto = setting_dto(system_settings::Model {
            key: "provider.secret".into(),
            value_json: "\"raw-secret\"".into(),
            value_type: "string".into(),
            is_secret: true,
            updated_by_admin_id: None,
            updated_at: now,
            reason: "rotation".into(),
        });
        assert_eq!(dto.masked_value, SECRET_MASK_LITERAL);
        assert_eq!(
            dto.fingerprint.as_deref().map(str::len),
            Some(SECRET_FINGERPRINT_CHARS)
        );
    }

    #[tokio::test]
    async fn secret_setting_change_is_audited_without_storing_raw_audit_values() {
        let database = Database::connect("sqlite::memory:")
            .await
            .expect("connect sqlite");
        let manager = SchemaManager::new(&database);
        for migration in Migrator::migrations() {
            migration.up(&manager).await.expect("apply migration");
        }

        let setting = patch_setting(
            &database,
            "admin-1",
            AdminSettingsPatchRequest {
                key: "mypay.webhook_secret".into(),
                value_json: Value::String("rotate-me".into()),
                value_type: "string".into(),
                is_secret: true,
                reason: "credential rotation".into(),
            },
        )
        .await
        .expect("persist setting and audit atomically");

        let audit = setting_audit_log::Entity::find()
            .one(&database)
            .await
            .expect("read audit")
            .expect("audit exists");
        assert_eq!(setting.value_json, "\"rotate-me\"");
        assert_eq!(audit.new_value_json, SECRET_MASK_LITERAL);
        assert_ne!(audit.new_value_json, setting.value_json);
    }
}
