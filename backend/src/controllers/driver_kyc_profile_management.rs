//! Driver profile and KYC HTTP endpoints; lifecycle rules reside in the domain module.

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use chrono::Utc;
use loco_rs::app::AppContext;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, QueryOrder, Set,
    TransactionTrait,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    controllers::error::StandardError,
    domain::driver_kyc_lifecycle_policy as kyc,
    models::_entities::{driver_documents, file_objects, users},
};

#[derive(Serialize)]
pub struct Envelope<T> {
    data: T,
    request_id: String,
}
fn envelope<T>(data: T) -> Envelope<T> {
    Envelope {
        data,
        request_id: Uuid::new_v4().to_string(),
    }
}
#[derive(Deserialize)]
pub struct ProfileUpdate {
    #[serde(default)]
    full_name: Option<String>,
    #[serde(default)]
    primary_phone: Option<String>,
    #[serde(default)]
    primary_phone_network: Option<String>,
    #[serde(default)]
    secondary_phone: Option<String>,
    #[serde(default)]
    secondary_phone_network: Option<String>,
}
#[derive(Deserialize)]
pub struct DocumentUpload {
    document_type: String,
    file_ref: String,
    #[serde(default)]
    issued_at: Option<String>,
    #[serde(default)]
    expires_at: Option<String>,
}
#[derive(Deserialize)]
pub struct KycDecision {
    reason: String,
}
#[derive(Serialize)]
pub struct ProfileDto {
    id: String,
    user_id: String,
    full_name: String,
    email: String,
    gender: String,
    birth_date: String,
    primary_phone: String,
    primary_phone_network: String,
    secondary_phone: String,
    secondary_phone_network: String,
    vehicle_type_id: String,
    vehicle_plate_number: String,
    vehicle_brand: String,
    vehicle_model: String,
    vehicle_color: String,
    driver_state: String,
    kyc_state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    final_approved_at: Option<String>,
}
#[derive(Serialize)]
pub struct DocumentDto {
    id: String,
    driver_id: String,
    document_type: String,
    file_ref: String,
    status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    issued_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    expires_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rejection_reason: Option<String>,
    created_at: String,
    updated_at: String,
}

pub async fn get_profile(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<Json<Envelope<ProfileDto>>, StandardError> {
    let (_, driver, user) = kyc::current_driver(&ctx, &headers).await?;
    Ok(Json(envelope(profile_dto(driver, user))))
}

pub async fn update_profile(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<ProfileUpdate>,
) -> Result<Json<Envelope<ProfileDto>>, StandardError> {
    let (_, driver, user) = kyc::current_driver(&ctx, &headers).await?;
    if [
        body.full_name.as_deref(),
        body.primary_phone.as_deref(),
        body.primary_phone_network.as_deref(),
        body.secondary_phone.as_deref(),
        body.secondary_phone_network.as_deref(),
    ]
    .iter()
    .all(|item| item.is_none())
    {
        return Err(StandardError::BadRequest(
            "at least one profile field is required".into(),
        ));
    }
    let tx = ctx.db.begin().await.map_err(kyc::database_error)?;
    let mut user_active = user.into_active_model();
    if let Some(value) = body.full_name.as_deref() {
        user_active.full_name = Set(kyc::required(value, "full_name")?);
    }
    if let Some(value) = body.primary_phone.as_deref() {
        user_active.phone = Set(kyc::required(value, "primary_phone")?);
    }
    if let Some(value) = body.primary_phone_network.as_deref() {
        user_active.phone_network = Set(kyc::required(value, "primary_phone_network")?);
    }
    user_active.updated_at = Set(Utc::now().naive_utc());
    let user = user_active.update(&tx).await.map_err(kyc::database_error)?;
    let mut driver_active = driver.into_active_model();
    if let Some(value) = body.secondary_phone.as_deref() {
        driver_active.secondary_phone = Set(kyc::required(value, "secondary_phone")?);
    }
    if let Some(value) = body.secondary_phone_network.as_deref() {
        driver_active.secondary_phone_network =
            Set(kyc::required(value, "secondary_phone_network")?);
    }
    driver_active.updated_at = Set(Utc::now().to_rfc3339());
    let driver = driver_active
        .update(&tx)
        .await
        .map_err(kyc::database_error)?;
    kyc::audit(
        &tx,
        &user.id,
        "driver_profile_updated",
        serde_json::json!({"driver_id": driver.id}),
    )
    .await?;
    tx.commit().await.map_err(kyc::database_error)?;
    Ok(Json(envelope(profile_dto(driver, user))))
}

pub async fn list_documents(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<Json<Envelope<Vec<DocumentDto>>>, StandardError> {
    let (_, driver, _) = kyc::current_driver(&ctx, &headers).await?;
    let documents = driver_documents::Entity::find()
        .filter(driver_documents::Column::DriverId.eq(driver.id))
        .order_by_asc(driver_documents::Column::DocumentType)
        .all(&ctx.db)
        .await
        .map_err(kyc::database_error)?;
    Ok(Json(envelope(
        documents.into_iter().map(document_dto).collect(),
    )))
}

pub async fn upload_document(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<DocumentUpload>,
) -> Result<Json<Envelope<DocumentDto>>, StandardError> {
    let (actor, driver, _) = kyc::current_driver(&ctx, &headers).await?;
    if !kyc::REQUIRED_DOCUMENT_TYPES.contains(&body.document_type.as_str()) {
        return Err(StandardError::BadRequest(
            "unsupported document_type".into(),
        ));
    }
    let (issued_at, expires_at) =
        kyc::validate_document_dates(body.issued_at.as_deref(), body.expires_at.as_deref())?;
    let file = file_objects::Entity::find()
        .filter(file_objects::Column::FileRef.eq(kyc::required(&body.file_ref, "file_ref")?))
        .one(&ctx.db)
        .await
        .map_err(kyc::database_error)?
        .filter(|file| {
            file.owner_user_id.as_deref() == Some(actor.id.as_str())
                && file.kind == "driver_kyc_document"
                && file.scan_state == "clean"
        })
        .ok_or_else(|| {
            StandardError::BadRequest("file_ref is not an accessible clean KYC document".into())
        })?;
    let now = Utc::now().to_rfc3339();
    let existing = driver_documents::Entity::find()
        .filter(driver_documents::Column::DriverId.eq(&driver.id))
        .filter(driver_documents::Column::DocumentType.eq(&body.document_type))
        .one(&ctx.db)
        .await
        .map_err(kyc::database_error)?;
    let document = match existing {
        Some(item) => {
            let mut active = item.into_active_model();
            active.file_ref = Set(file.file_ref);
            active.status = Set("pending".into());
            active.issued_at = Set(issued_at);
            active.expires_at = Set(expires_at);
            active.reviewer_id = Set(None);
            active.reviewed_at = Set(None);
            active.rejection_reason = Set(None);
            active.updated_at = Set(now);
            active.update(&ctx.db).await.map_err(kyc::database_error)?
        }
        None => driver_documents::ActiveModel {
            id: Set(Uuid::new_v4().to_string()),
            driver_id: Set(driver.id.clone()),
            document_type: Set(body.document_type),
            file_ref: Set(file.file_ref),
            status: Set("pending".into()),
            issued_at: Set(issued_at),
            expires_at: Set(expires_at),
            created_at: Set(now.clone()),
            updated_at: Set(now),
            ..Default::default()
        }
        .insert(&ctx.db)
        .await
        .map_err(kyc::database_error)?,
    };
    Ok(Json(envelope(document_dto(document))))
}

pub async fn submit_kyc(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<Json<Envelope<serde_json::Value>>, StandardError> {
    let (_, driver, _) = kyc::current_driver(&ctx, &headers).await?;
    kyc::ensure_documents_current(&ctx, &driver.id).await?;
    if !matches!(
        driver.kyc_state.as_str(),
        "documents_pending" | "rejected" | "expired"
    ) {
        return Err(StandardError::Conflict("ERR_DRIVER_DOCS_PENDING".into()));
    }
    let mut active = driver.into_active_model();
    active.kyc_state = Set("under_review".into());
    active.updated_at = Set(Utc::now().to_rfc3339());
    active.update(&ctx.db).await.map_err(kyc::database_error)?;
    Ok(Json(envelope(serde_json::json!({}))))
}

pub async fn review_queue(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<Json<Envelope<Vec<ProfileDto>>>, StandardError> {
    let admin = crate::controllers::auth::authentication_security_and_password_recovery::require_admin_permission(&ctx, &headers, 16).await?;
    let queued = crate::models::_entities::drivers::Entity::find()
        .filter(crate::models::_entities::drivers::Column::KycState.eq("under_review"))
        .order_by_asc(crate::models::_entities::drivers::Column::UpdatedAt)
        .all(&ctx.db)
        .await
        .map_err(kyc::database_error)?;
    let mut response = Vec::with_capacity(queued.len());
    for driver in queued {
        let user = users::Entity::find_by_id(&driver.user_id)
            .one(&ctx.db)
            .await
            .map_err(kyc::database_error)?
            .ok_or_else(|| StandardError::InternalServerError("driver user missing".into()))?;
        response.push(profile_dto(driver, user));
    }
    let _ = admin;
    Ok(Json(envelope(response)))
}
pub async fn approve(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(driver_id): Path<String>,
    Json(body): Json<KycDecision>,
) -> Result<Json<Envelope<ProfileDto>>, StandardError> {
    let (driver, user) = kyc::decide(&ctx, &headers, &driver_id, &body.reason, true).await?;
    Ok(Json(envelope(profile_dto(driver, user))))
}
pub async fn reject(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Path(driver_id): Path<String>,
    Json(body): Json<KycDecision>,
) -> Result<Json<Envelope<ProfileDto>>, StandardError> {
    let (driver, user) = kyc::decide(&ctx, &headers, &driver_id, &body.reason, false).await?;
    Ok(Json(envelope(profile_dto(driver, user))))
}

fn profile_dto(driver: crate::models::_entities::drivers::Model, user: users::Model) -> ProfileDto {
    ProfileDto {
        id: driver.id,
        user_id: driver.user_id,
        full_name: user.full_name,
        email: user.email,
        gender: driver.gender,
        birth_date: driver.birth_date,
        primary_phone: user.phone,
        primary_phone_network: user.phone_network,
        secondary_phone: driver.secondary_phone,
        secondary_phone_network: driver.secondary_phone_network,
        vehicle_type_id: driver.vehicle_type_id,
        vehicle_plate_number: driver.vehicle_plate_number,
        vehicle_brand: driver.vehicle_brand,
        vehicle_model: driver.vehicle_model,
        vehicle_color: driver.vehicle_color,
        driver_state: driver.driver_state,
        kyc_state: driver.kyc_state,
        final_approved_at: driver.final_approved_at,
    }
}
fn document_dto(item: driver_documents::Model) -> DocumentDto {
    DocumentDto {
        id: item.id,
        driver_id: item.driver_id,
        document_type: item.document_type,
        file_ref: item.file_ref,
        status: item.status,
        issued_at: item.issued_at,
        expires_at: item.expires_at,
        rejection_reason: item.rejection_reason,
        created_at: item.created_at,
        updated_at: item.updated_at,
    }
}
