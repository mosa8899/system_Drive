//! File-object HTTP surface (`POST /api/v1/files/uploads`,
//! `POST /api/v1/files/{file_ref}/complete`,
//! `POST /api/v1/files/{file_ref}/signed-access`).
//!
//! The handlers are thin adapters: authentication, request validation, and
//! envelope construction are here; durable rules are in the domain policy.

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    response::IntoResponse,
    Json,
};
use loco_rs::app::AppContext;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    controllers::{
        auth::authentication_security_and_password_recovery as security, error::StandardError,
    },
    domain::file_object_intent_policy as policy,
    models::_entities::file_objects,
};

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

#[derive(Debug, Deserialize)]
pub struct CreateIntentRequest {
    kind: String,
    mime_type: String,
    size_bytes: i32,
    sha256: String,
    context_type: String,
    #[serde(default)]
    context_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SignedAccessRequest {
    purpose: String,
    #[serde(default)]
    expires_in_seconds: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct FileObjectDto {
    file_ref: String,
    kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    owner_user_id: Option<String>,
    context_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    context_id: Option<String>,
    mime_type: String,
    size_bytes: i32,
    sha256: String,
    scan_state: String,
    retention_class: String,
    created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    expires_at: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct FileUploadIntentResponse {
    file: FileObjectDto,
    upload_url: String,
    upload_headers: serde_json::Value,
    upload_expires_at: String,
}

#[derive(Debug, Serialize)]
pub struct FileSignedAccessResponse {
    file_ref: String,
    signed_url: String,
    expires_at: String,
}

fn to_dto(model: file_objects::Model) -> FileObjectDto {
    FileObjectDto {
        file_ref: model.file_ref,
        kind: model.kind,
        owner_user_id: model.owner_user_id,
        context_type: model.context_type,
        context_id: model.context_id,
        mime_type: model.mime_type,
        size_bytes: model.size_bytes,
        sha256: model.sha256,
        scan_state: model.scan_state,
        retention_class: model.retention_class,
        created_at: model.created_at,
        expires_at: model.expires_at,
    }
}

/// `POST /api/v1/files/uploads` — `files.createUploadIntent`.
pub async fn create_upload_intent(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<CreateIntentRequest>,
) -> Result<impl IntoResponse, StandardError> {
    let actor = security::authenticated_user(&ctx, &headers).await?;
    let outcome = policy::create_upload_intent(
        &ctx.db,
        &actor.id,
        policy::FileUploadCreateInput {
            kind: body.kind,
            mime_type: body.mime_type,
            size_bytes: body.size_bytes,
            sha256: body.sha256,
            context_type: body.context_type,
            context_id: body.context_id,
        },
    )
    .await?;
    let response = FileUploadIntentResponse {
        file: to_dto(outcome.file),
        upload_url: outcome.upload_url,
        upload_headers: outcome.upload_headers,
        upload_expires_at: outcome.upload_expires_at,
    };
    Ok(Json(envelope(response)))
}

/// `POST /api/v1/files/{file_ref}/complete` — `files.completeUpload`.
pub async fn complete_upload(
    Path(file_ref): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    let actor = security::authenticated_user(&ctx, &headers).await?;
    let file = policy::complete_upload(&ctx.db, &actor.id, &actor.role, &file_ref).await?;
    Ok(Json(envelope(to_dto(file))))
}

/// `POST /api/v1/files/{file_ref}/signed-access` — `files.createSignedAccess`.
pub async fn create_signed_access(
    Path(file_ref): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<SignedAccessRequest>,
) -> Result<impl IntoResponse, StandardError> {
    let actor = security::authenticated_user(&ctx, &headers).await?;
    let ip_address = headers
        .get("x-forwarded-for")
        .or_else(|| headers.get("x-real-ip"))
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .split(',')
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    let user_agent = headers
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let (signed_url, expires_at) = policy::create_signed_access(
        &ctx.db,
        &actor.id,
        &actor.role,
        &file_ref,
        policy::SignedAccessInput {
            purpose: body.purpose,
            expires_in_seconds: body.expires_in_seconds,
        },
        &ip_address,
        &user_agent,
    )
    .await?;
    Ok(Json(envelope(FileSignedAccessResponse {
        file_ref,
        signed_url,
        expires_at,
    })))
}
