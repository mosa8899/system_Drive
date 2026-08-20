//! KYC state transitions and persistence guards shared by the driver endpoints.

use axum::http::HeaderMap;
use chrono::{DateTime, Utc};
use loco_rs::app::AppContext;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, Set, TransactionTrait,
};
use uuid::Uuid;

use crate::{
    controllers::{
        auth::authentication_security_and_password_recovery as authorization, error::StandardError,
    },
    models::_entities::{
        auth_audit_log, driver_background_checks, driver_documents, drivers, users,
    },
};

const VERIFY_DRIVERS: i64 = 16;
pub(crate) const REQUIRED_DOCUMENT_TYPES: [&str; 8] = [
    "national_id",
    "driver_license",
    "vehicle_registration",
    "vehicle_insurance",
    "vehicle_inspection",
    "criminal_record_certificate",
    "profile_photo",
    "vehicle_photo",
];

pub(crate) async fn current_driver(
    ctx: &AppContext,
    headers: &HeaderMap,
) -> Result<
    (
        authorization::AuthenticatedUser,
        drivers::Model,
        users::Model,
    ),
    StandardError,
> {
    let actor = authorization::authenticated_user(ctx, headers).await?;
    if actor.role != "driver" {
        return Err(StandardError::Forbidden("driver role required".into()));
    }
    let driver = drivers::Entity::find()
        .filter(drivers::Column::UserId.eq(&actor.id))
        .one(&ctx.db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("driver profile not found".into()))?;
    let user = users::Entity::find_by_id(&actor.id)
        .one(&ctx.db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::InternalServerError("driver user missing".into()))?;
    Ok((actor, driver, user))
}

pub(crate) async fn ensure_documents_current(
    ctx: &AppContext,
    driver_id: &str,
) -> Result<(), StandardError> {
    let documents = driver_documents::Entity::find()
        .filter(driver_documents::Column::DriverId.eq(driver_id))
        .all(&ctx.db)
        .await
        .map_err(database_error)?;
    let incomplete = REQUIRED_DOCUMENT_TYPES.iter().any(|kind| {
        !documents.iter().any(|document| {
            document.document_type == *kind
                && document.expires_at.as_deref().is_none_or(|expires| {
                    DateTime::parse_from_rfc3339(expires)
                        .is_ok_and(|date| date.with_timezone(&Utc) > Utc::now())
                })
        })
    });
    if incomplete {
        return Err(StandardError::Conflict("ERR_DRIVER_DOCS_PENDING".into()));
    }
    Ok(())
}

pub(crate) fn validate_document_dates(
    issued: Option<&str>,
    expires: Option<&str>,
) -> Result<(Option<String>, Option<String>), StandardError> {
    let issued = issued.map(parse_date).transpose()?;
    let expires = expires.map(parse_date).transpose()?;
    if expires
        .as_ref()
        .is_some_and(|end| issued.as_ref().is_some_and(|start| end <= start))
    {
        return Err(StandardError::BadRequest(
            "expires_at must follow issued_at".into(),
        ));
    }
    Ok((issued, expires))
}

pub(crate) async fn decide(
    ctx: &AppContext,
    headers: &HeaderMap,
    driver_id: &str,
    reason: &str,
    approved: bool,
) -> Result<(drivers::Model, users::Model), StandardError> {
    let admin = authorization::require_admin_permission(ctx, headers, VERIFY_DRIVERS).await?;
    let reason = required(reason, "reason")?;
    let driver = drivers::Entity::find_by_id(driver_id)
        .one(&ctx.db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::NotFound("driver not found".into()))?;
    if driver.kyc_state != "under_review" {
        return Err(StandardError::Conflict("ERR_DRIVER_DOCS_PENDING".into()));
    }
    if approved {
        ensure_documents_current(ctx, driver_id).await?;
        let check = driver_background_checks::Entity::find()
            .filter(driver_background_checks::Column::DriverId.eq(driver_id))
            .one(&ctx.db)
            .await
            .map_err(database_error)?;
        if check.is_none_or(|item| item.result != "passed") {
            return Err(StandardError::ForbiddenCode(
                "ERR_DRIVER_NOT_APPROVED".into(),
            ));
        }
    }
    let tx = ctx.db.begin().await.map_err(database_error)?;
    let now = Utc::now().to_rfc3339();
    let mut active = driver.into_active_model();
    active.kyc_state = Set(if approved { "approved" } else { "rejected" }.into());
    active.final_approved_at = Set(approved.then(|| now.clone()));
    active.updated_at = Set(now);
    let driver = active.update(&tx).await.map_err(database_error)?;
    if approved {
        driver_documents::Entity::update_many()
            .col_expr(
                driver_documents::Column::Status,
                sea_orm::sea_query::Expr::value("approved"),
            )
            .col_expr(
                driver_documents::Column::ReviewerId,
                sea_orm::sea_query::Expr::value(admin.id.clone()),
            )
            .col_expr(
                driver_documents::Column::ReviewedAt,
                sea_orm::sea_query::Expr::value(Utc::now().to_rfc3339()),
            )
            .col_expr(
                driver_documents::Column::RejectionReason,
                sea_orm::sea_query::Expr::value(Option::<String>::None),
            )
            .filter(driver_documents::Column::DriverId.eq(driver_id))
            .exec(&tx)
            .await
            .map_err(database_error)?;
    } else {
        driver_documents::Entity::update_many()
            .col_expr(
                driver_documents::Column::Status,
                sea_orm::sea_query::Expr::value("rejected"),
            )
            .col_expr(
                driver_documents::Column::RejectionReason,
                sea_orm::sea_query::Expr::value(reason.clone()),
            )
            .filter(driver_documents::Column::DriverId.eq(driver_id))
            .exec(&tx)
            .await
            .map_err(database_error)?;
    }
    audit(
        &tx,
        &admin.id,
        if approved {
            "driver_kyc_approved"
        } else {
            "driver_kyc_rejected"
        },
        serde_json::json!({"driver_id": driver_id, "reason": reason}),
    )
    .await?;
    tx.commit().await.map_err(database_error)?;
    let user = users::Entity::find_by_id(&driver.user_id)
        .one(&ctx.db)
        .await
        .map_err(database_error)?
        .ok_or_else(|| StandardError::InternalServerError("driver user missing".into()))?;
    Ok((driver, user))
}

pub(crate) async fn audit(
    tx: &sea_orm::DatabaseTransaction,
    user_id: &str,
    action: &str,
    payload: serde_json::Value,
) -> Result<(), StandardError> {
    auth_audit_log::ActiveModel {
        user_id: Set(Some(user_id.into())),
        action: Set(action.into()),
        ip_address: Set(String::new()),
        user_agent: Set(String::new()),
        request_id: Set(Uuid::new_v4().to_string()),
        payload_json: Set(payload.to_string()),
        created_at: Set(Utc::now().naive_utc()),
        ..Default::default()
    }
    .insert(tx)
    .await
    .map_err(database_error)?;
    Ok(())
}
pub(crate) fn required(value: &str, field: &str) -> Result<String, StandardError> {
    let value = value.trim();
    if value.is_empty() {
        Err(StandardError::BadRequest(format!("{field} is required")))
    } else {
        Ok(value.into())
    }
}
pub(crate) fn database_error(error: sea_orm::DbErr) -> StandardError {
    StandardError::InternalServerError(format!("driver KYC database failure: {error}"))
}
fn parse_date(value: &str) -> Result<String, StandardError> {
    DateTime::parse_from_rfc3339(value)
        .map(|date| date.with_timezone(&Utc).to_rfc3339())
        .map_err(|_| StandardError::BadRequest("document dates must be RFC3339".into()))
}
