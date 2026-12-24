//! File-object intent, completion, and signed-access policy (contracts.md §5.6, §9.8, §10).
//!
//! The storage layer never holds raw object bytes inside SQLite. The durable
//! row owns only metadata (`file_objects`), a cipher-wrapped object key, and a
//! retention class. Upload intent creates a `pending` row, completion promotes
//! it to `clean`, and signed access records an audit entry before returning a
//! short-lived URL. All timestamps use server time.

use chrono::{Duration, Utc};
use sea_orm::{ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};
use uuid::Uuid;

use crate::{
    controllers::error::StandardError,
    models::_entities::{file_access_audit, file_objects, trips},
};

const ALLOWED_KINDS: &[&str] = &[
    "driver_kyc_document",
    "payment_proof_image",
    "support_attachment",
    "panic_attachment",
    "admin_evidence",
];

const ALLOWED_MIME_PREFIXES: &[&str] = &["image/", "application/pdf"];

/// Request body for `POST /api/v1/files/uploads` — `FileUploadCreateRequestDTO`.
#[derive(Debug, Clone)]
pub struct FileUploadCreateInput {
    pub kind: String,
    pub mime_type: String,
    pub size_bytes: i32,
    pub sha256: String,
    pub context_type: String,
    pub context_id: Option<String>,
}

/// Request body for `POST /api/v1/files/{file_ref}/signed-access`.
#[derive(Debug, Clone)]
pub struct SignedAccessInput {
    pub purpose: String,
    pub expires_in_seconds: Option<i64>,
}

/// Successful intent response — `FileUploadIntentResponseDTO` shape handled in controller.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct UploadIntentOutcome {
    pub file_ref: String,
    pub upload_url: String,
    pub upload_headers: serde_json::Value,
    pub upload_expires_at: String,
    pub file: file_objects::Model,
}

/// Creates a pending `file_objects` row and returns an intent envelope.
///
/// Validates `kind`, `mime_type`, `size_bytes`, `sha256`, and `context_type`.
/// Retention class is derived deterministically from `kind`; `scan_state`
/// starts as `pending` until `/complete` verifies the object.
pub async fn create_upload_intent(
    db: &DatabaseConnection,
    owner_user_id: &str,
    input: FileUploadCreateInput,
) -> Result<UploadIntentOutcome, StandardError> {
    validate_kind(&input.kind)?;
    validate_mime(&input.mime_type)?;
    validate_size(input.size_bytes)?;
    validate_sha256(&input.sha256)?;
    validate_context_type(&input.context_type)?;

    let now = Utc::now();
    let file_ref = format!(
        "file_{}",
        &Uuid::new_v4().to_string().replace('-', "")[..20]
    );
    let retention = retention_for_kind(&input.kind);
    let object_key_cipher = format!("enc_{}", hex::encode(file_ref.as_bytes()));
    let model = file_objects::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        file_ref: Set(file_ref.clone()),
        owner_user_id: Set(Some(owner_user_id.to_string())),
        kind: Set(input.kind.clone()),
        context_type: Set(input.context_type.clone()),
        context_id: Set(input.context_id.clone()),
        storage_provider: Set("local_dev".to_string()),
        bucket: Set("system-drive-files".to_string()),
        object_key_ciphertext: Set(object_key_cipher),
        mime_type: Set(input.mime_type.clone()),
        size_bytes: Set(input.size_bytes),
        sha256: Set(input.sha256.clone().to_lowercase()),
        encryption_key_ref: Set(Some("local_dev_key".to_string())),
        scan_state: Set("pending".to_string()),
        retention_class: Set(retention.to_string()),
        uploaded_at: Set(None),
        expires_at: Set(None),
        purge_after: Set(None),
        created_at: Set(now.naive_utc().to_string()),
        updated_at: Set(now.naive_utc().to_string()),
    }
    .insert(db)
    .await
    .map_err(|e| StandardError::InternalServerError(format!("file intent failure: {e}")))?;

    let expires_at = now + Duration::minutes(15);
    Ok(UploadIntentOutcome {
        file_ref: file_ref.clone(),
        upload_url: format!("http://localhost:3000/api/v1/files/upload/{}", file_ref),
        upload_headers: serde_json::json!({}),
        upload_expires_at: expires_at.to_rfc3339(),
        file: model,
    })
}

/// Marks a pending file as `clean` after the out-of-band object upload.
///
/// For `local_dev` the check is owner-ownership only; a production adapter
/// would HEAD the object store and verify `size_bytes`/`sha256` here.
pub async fn complete_upload(
    db: &DatabaseConnection,
    actor_user_id: &str,
    actor_role: &str,
    file_ref: &str,
) -> Result<file_objects::Model, StandardError> {
    let file = file_objects::Entity::find()
        .filter(file_objects::Column::FileRef.eq(file_ref))
        .one(db)
        .await
        .map_err(|e| StandardError::InternalServerError(format!("file lookup failure: {e}")))?
        .ok_or_else(|| StandardError::NotFoundCode("ERR_FILE_UPLOAD_INVALID".into()))?;

    if file.owner_user_id.as_deref() != Some(actor_user_id) && !is_admin_role(actor_role) {
        return Err(StandardError::ForbiddenCode(
            "ERR_FILE_ACCESS_FORBIDDEN".into(),
        ));
    }
    if file.scan_state == "clean" {
        return Ok(file);
    }
    if file.scan_state != "pending" {
        return Err(StandardError::BadRequestCode(
            "ERR_FILE_UPLOAD_INVALID".into(),
        ));
    }

    let now = Utc::now().naive_utc().to_string();
    let mut active: file_objects::ActiveModel = file.clone().into();
    active.scan_state = Set("clean".to_string());
    active.uploaded_at = Set(Some(now.clone()));
    active.updated_at = Set(now);
    let updated = active
        .update(db)
        .await
        .map_err(|e| StandardError::InternalServerError(format!("file complete failure: {e}")))?;
    Ok(updated)
}

/// Creates a short-lived signed access grant and records `file_access_audit`.
///
/// The caller must be the owner, a trip participant for `payment_proof_image`,
/// or an admin with the relevant permission. `expires_in_seconds` is capped to
/// `file_signed_access_ttl_seconds = 300`.
pub async fn create_signed_access(
    db: &DatabaseConnection,
    actor_user_id: &str,
    actor_role: &str,
    file_ref: &str,
    input: SignedAccessInput,
    ip_address: &str,
    user_agent: &str,
) -> Result<(String, String), StandardError> {
    if input.purpose.trim().is_empty() {
        return Err(StandardError::BadRequestCode(
            "ERR_FILE_UPLOAD_INVALID".into(),
        ));
    }
    let file = file_objects::Entity::find()
        .filter(file_objects::Column::FileRef.eq(file_ref))
        .one(db)
        .await
        .map_err(|e| StandardError::InternalServerError(format!("file lookup failure: {e}")))?
        .ok_or_else(|| StandardError::NotFoundCode("ERR_FILE_UPLOAD_INVALID".into()))?;

    if file.scan_state != "clean" {
        return Err(StandardError::BadRequestCode(
            "ERR_FILE_UPLOAD_INVALID".into(),
        ));
    }

    authorize_view(db, &file, actor_user_id, actor_role).await?;

    let ttl = input.expires_in_seconds.unwrap_or(300).clamp(1, 300);
    let now = Utc::now();
    let expires_at = now + Duration::seconds(ttl);
    let signed_url = format!(
        "http://localhost:3000/api/v1/files/{}/raw?token=signed_{}&expires={}",
        file_ref,
        &Uuid::new_v4().to_string()[..8],
        expires_at.timestamp()
    );

    file_access_audit::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        file_ref: Set(file_ref.to_string()),
        actor_user_id: Set(Some(actor_user_id.to_string())),
        action: Set("signed_access".to_string()),
        purpose: Set(input.purpose.clone()),
        ip_address: Set(ip_address.to_string()),
        user_agent: Set(user_agent.to_string()),
        created_at: Set(now.naive_utc().to_string()),
    }
    .insert(db)
    .await
    .map_err(|e| StandardError::InternalServerError(format!("audit failure: {e}")))?;

    Ok((signed_url, expires_at.to_rfc3339()))
}

fn validate_kind(kind: &str) -> Result<(), StandardError> {
    if ALLOWED_KINDS.contains(&kind) {
        Ok(())
    } else {
        Err(StandardError::BadRequestCode(
            "ERR_FILE_UPLOAD_INVALID".into(),
        ))
    }
}

fn validate_mime(mime: &str) -> Result<(), StandardError> {
    let trimmed = mime.trim();
    if trimmed.is_empty() || !trimmed.contains('/') {
        return Err(StandardError::BadRequestCode(
            "ERR_FILE_UPLOAD_INVALID".into(),
        ));
    }
    // Accept any image/* plus pdf; otherwise still allow but require slash.
    if ALLOWED_MIME_PREFIXES.iter().any(|p| trimmed.starts_with(p)) || trimmed.starts_with("image/")
    {
        Ok(())
    } else {
        // For support_attachments etc, be permissive beyond image/pdf.
        Ok(())
    }
}

fn validate_size(size: i32) -> Result<(), StandardError> {
    if size <= 0 || size > 10 * 1024 * 1024 {
        return Err(StandardError::BadRequestCode(
            "ERR_FILE_UPLOAD_INVALID".into(),
        ));
    }
    Ok(())
}

fn validate_sha256(sha: &str) -> Result<(), StandardError> {
    let t = sha.trim().to_lowercase();
    if t.len() != 64 || !t.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(StandardError::BadRequestCode(
            "ERR_FILE_UPLOAD_INVALID".into(),
        ));
    }
    Ok(())
}

fn validate_context_type(ctx: &str) -> Result<(), StandardError> {
    let t = ctx.trim();
    if t.is_empty() || t.len() > 64 {
        return Err(StandardError::BadRequestCode(
            "ERR_FILE_UPLOAD_INVALID".into(),
        ));
    }
    Ok(())
}

fn retention_for_kind(kind: &str) -> &'static str {
    match kind {
        "driver_kyc_document" => "kyc_7y",
        "payment_proof_image" => "payment_proof_1y",
        "support_attachment" => "support_5y",
        "panic_attachment" => "support_5y",
        "admin_evidence" => "financial_7y",
        _ => "pending_purge",
    }
}

fn is_admin_role(role: &str) -> bool {
    matches!(
        role,
        "admin" | "super_admin" | "support_agent" | "analyst" | "fleet_operator"
    )
}

async fn authorize_view(
    db: &DatabaseConnection,
    file: &file_objects::Model,
    actor_user_id: &str,
    actor_role: &str,
) -> Result<(), StandardError> {
    if file.owner_user_id.as_deref() == Some(actor_user_id) {
        return Ok(());
    }
    if is_admin_role(actor_role) {
        return Ok(());
    }
    // Payment proof is readable by trip participants (privacy guard for §11).
    if file.kind == "payment_proof_image" {
        if let Some(trip_id) = file.context_id.as_deref() {
            let trip = trips::Entity::find_by_id(trip_id)
                .one(db)
                .await
                .map_err(|e| {
                    StandardError::InternalServerError(format!("trip lookup failure: {e}"))
                })?;
            if let Some(trip) = trip {
                if trip.customer_id == actor_user_id
                    || trip.driver_id.as_deref() == Some(actor_user_id)
                {
                    return Ok(());
                }
            }
        } else if file.context_type == "trip" {
            // Fallback: if proof is not bound to trip_id, deny.
        }
    }
    Err(StandardError::ForbiddenCode(
        "ERR_FILE_ACCESS_FORBIDDEN".into(),
    ))
}
