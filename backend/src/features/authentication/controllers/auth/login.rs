use std::time::Duration;

use axum::{extract::State, http::HeaderMap, response::IntoResponse, Json};
use chrono::Utc;
use loco_rs::app::AppContext;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, EntityTrait, IntoActiveModel, QueryFilter, Set,
    TransactionTrait,
};
use serde::Serialize;
use uuid::Uuid;

use system_drive_shared_runtime::{
    hash_password, issue_access_token, issue_refresh_token, ttl_seconds_from_exp, verify_password,
    verify_refresh_token, JwtConfig,
};

use super::super::error::StandardError;
use super::authentication_security_and_password_recovery as security;
use super::dto::*;
use crate::models::_entities::{drivers, refresh_tokens, users, vehicle_types};

struct NewUser<'a> {
    id: &'a str,
    role: &'a str,
    gender: &'a str,
    email: &'a str,
    phone: &'a str,
    phone_network: &'a str,
    full_name: &'a str,
    password: &'a str,
    permissions_mask: i64,
}

struct IssuedTokenPair {
    response: AuthTokenPairResponse,
    refresh_token_id: String,
}

fn jwt_config() -> JwtConfig {
    JwtConfig::default()
}

fn envelope<T: Serialize>(data: T) -> ApiEnvelope<T> {
    ApiEnvelope {
        data,
        request_id: Uuid::new_v4().to_string(),
    }
}

async fn persist_refresh_token(
    ctx: &AppContext,
    id: &str,
    user_id: &str,
    raw: &str,
    exp: i64,
) -> Result<(), StandardError> {
    let expires_at = chrono::DateTime::from_timestamp(exp, 0)
        .unwrap_or_else(Utc::now)
        .naive_utc();
    refresh_tokens::ActiveModel {
        id: Set(id.to_string()),
        user_id: Set(user_id.to_string()),
        token_hash: Set(security::token_hash(raw)),
        expires_at: Set(expires_at),
        created_at: Set(Utc::now().naive_utc()),
        ..Default::default()
    }
    .insert(&ctx.db)
    .await
    .map_err(|error| {
        StandardError::InternalServerError(format!("persist refresh token: {error}"))
    })?;
    Ok(())
}

async fn issue_pair(
    ctx: &AppContext,
    user_id: &str,
    role: &str,
    gender: &str,
    token_version: u32,
    permissions_mask: i64,
) -> Result<IssuedTokenPair, StandardError> {
    let secret = security::jwt_secret()?;
    let config = jwt_config();
    let access_token = issue_access_token(&secret, user_id, role, gender, token_version, &config)
        .map_err(|error| {
        StandardError::InternalServerError(format!("issue access token: {error}"))
    })?;
    let refresh_token = issue_refresh_token(&secret, user_id, role, gender, token_version, &config)
        .map_err(|error| {
            StandardError::InternalServerError(format!("issue refresh token: {error}"))
        })?;
    let claims = verify_refresh_token(&secret, &refresh_token).map_err(|error| {
        StandardError::InternalServerError(format!("verify issued refresh token: {error}"))
    })?;
    let refresh_token_id = Uuid::new_v4().to_string();
    persist_refresh_token(ctx, &refresh_token_id, user_id, &refresh_token, claims.exp).await?;

    Ok(IssuedTokenPair {
        refresh_token_id,
        response: AuthTokenPairResponse {
            access_token,
            refresh_token,
            token_type: "Bearer".into(),
            expires_in: ttl_seconds_from_exp(claims.exp),
            session: AuthSession {
                user_id: user_id.to_string(),
                role: role.to_string(),
                gender: gender.to_string(),
                token_version: i64::from(token_version),
                permissions_mask,
            },
        },
    })
}

async fn check_existing(ctx: &AppContext, email: &str, phone: &str) -> Result<(), StandardError> {
    let existing = users::Entity::find()
        .filter(
            Condition::any()
                .add(users::Column::Email.eq(email))
                .add(users::Column::Phone.eq(phone)),
        )
        .one(&ctx.db)
        .await
        .map_err(|error| {
            StandardError::InternalServerError(format!("find existing user: {error}"))
        })?;
    if let Some(user) = existing {
        if user.email == email {
            return Err(StandardError::Conflict("ERR_AUTH_EMAIL_EXISTS".into()));
        }
        if user.phone == phone {
            return Err(StandardError::Conflict("ERR_AUTH_PHONE_EXISTS".into()));
        }
    }
    Ok(())
}

async fn find_user_by_identifier(
    ctx: &AppContext,
    identifier: &str,
) -> Result<users::Model, StandardError> {
    users::Entity::find()
        .filter(
            Condition::any()
                .add(users::Column::Email.eq(identifier))
                .add(users::Column::Phone.eq(identifier)),
        )
        .one(&ctx.db)
        .await
        .map_err(|error| StandardError::InternalServerError(format!("find user: {error}")))?
        .ok_or_else(|| StandardError::Unauthorized("invalid credentials".into()))
}

async fn create_user_row(
    ctx: &AppContext,
    user: NewUser<'_>,
) -> Result<users::Model, StandardError> {
    let password_hash = hash_password(user.password)
        .map_err(|error| StandardError::InternalServerError(format!("hash password: {error}")))?;
    let now = Utc::now().naive_utc();
    users::ActiveModel {
        id: Set(user.id.to_string()),
        role: Set(user.role.to_string()),
        permissions_mask: Set(user.permissions_mask),
        gender: Set(user.gender.to_string()),
        full_name: Set(user.full_name.to_string()),
        email: Set(user.email.to_string()),
        phone: Set(user.phone.to_string()),
        phone_network: Set(user.phone_network.to_string()),
        password_hash: Set(password_hash),
        token_version: Set(0),
        status: Set("active".to_string()),
        created_at: Set(now),
        updated_at: Set(now),
    }
    .insert(&ctx.db)
    .await
    .map_err(|error| StandardError::InternalServerError(format!("create user: {error}")))
}

pub async fn register_customer(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<RegisterCustomerRequest>,
) -> Result<impl IntoResponse, StandardError> {
    security::enforce_rate_limit(
        &ctx,
        &headers,
        "register:ip",
        &security::client_ip(&headers),
        3,
        Duration::from_secs(3600),
    )
    .await?;
    if body.password != body.password_confirm {
        return Err(StandardError::BadRequest("passwords do not match".into()));
    }
    check_existing(&ctx, &body.email, &body.phone).await?;
    let user_id = Uuid::new_v4().to_string();
    let full_name = body.full_name.as_deref().unwrap_or("");
    create_user_row(
        &ctx,
        NewUser {
            id: &user_id,
            role: "customer",
            gender: &body.gender,
            email: &body.email,
            phone: &body.phone,
            phone_network: "",
            full_name,
            password: &body.password,
            permissions_mask: 0,
        },
    )
    .await?;
    security::record_auth_event(
        &ctx,
        &headers,
        Some(&user_id),
        "customer_registered",
        serde_json::json!({}),
    )
    .await?;
    Ok(Json(envelope(
        issue_pair(&ctx, &user_id, "customer", &body.gender, 0, 0)
            .await?
            .response,
    )))
}

pub async fn register_driver(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<RegisterDriverRequest>,
) -> Result<impl IntoResponse, StandardError> {
    security::enforce_rate_limit(
        &ctx,
        &headers,
        "register:ip",
        &security::client_ip(&headers),
        3,
        Duration::from_secs(3600),
    )
    .await?;
    if body.password != body.password_confirm {
        return Err(StandardError::BadRequest("passwords do not match".into()));
    }
    check_existing(&ctx, &body.email, &body.primary_phone).await?;
    if !matches!(body.gender.as_str(), "male" | "female") {
        return Err(StandardError::BadRequest(
            "gender must be male or female".into(),
        ));
    }
    if body.full_name.trim().is_empty()
        || body.secondary_phone.trim().is_empty()
        || body.secondary_phone_network.trim().is_empty()
        || body.vehicle_plate_number.trim().is_empty()
        || body.vehicle_brand.trim().is_empty()
        || body.vehicle_model.trim().is_empty()
        || body.vehicle_color.trim().is_empty()
    {
        return Err(StandardError::BadRequest(
            "driver registration fields must not be blank".into(),
        ));
    }
    if vehicle_types::Entity::find_by_id(&body.vehicle_type_id)
        .one(&ctx.db)
        .await
        .map_err(|error| StandardError::InternalServerError(format!("find vehicle type: {error}")))?
        .is_none_or(|vehicle| vehicle.status != "active")
    {
        return Err(StandardError::BadRequest(
            "vehicle_type_id must reference an active vehicle type".into(),
        ));
    }
    let user_id = Uuid::new_v4().to_string();
    let password_hash = hash_password(&body.password)
        .map_err(|error| StandardError::InternalServerError(format!("hash password: {error}")))?;
    let tx = ctx.db.begin().await.map_err(|error| {
        StandardError::InternalServerError(format!("begin driver registration: {error}"))
    })?;
    let now = Utc::now().to_rfc3339();
    users::ActiveModel {
        id: Set(user_id.clone()),
        role: Set("driver".into()),
        permissions_mask: Set(0),
        gender: Set(body.gender.clone()),
        full_name: Set(body.full_name.trim().into()),
        email: Set(body.email.trim().into()),
        phone: Set(body.primary_phone.trim().into()),
        phone_network: Set(body.primary_phone_network.trim().into()),
        password_hash: Set(password_hash),
        token_version: Set(0),
        status: Set("active".into()),
        created_at: Set(Utc::now().naive_utc()),
        updated_at: Set(Utc::now().naive_utc()),
    }
    .insert(&tx)
    .await
    .map_err(|error| {
        StandardError::Conflict(format!("driver registration user write failed: {error}"))
    })?;
    drivers::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        user_id: Set(user_id.clone()),
        gender: Set(body.gender.clone()),
        birth_date: Set(body.birth_date.clone()),
        secondary_phone: Set(body.secondary_phone.trim().into()),
        secondary_phone_network: Set(body.secondary_phone_network.trim().into()),
        vehicle_type_id: Set(body.vehicle_type_id.clone()),
        vehicle_plate_number: Set(body.vehicle_plate_number.trim().into()),
        vehicle_brand: Set(body.vehicle_brand.trim().into()),
        vehicle_model: Set(body.vehicle_model.trim().into()),
        vehicle_color: Set(body.vehicle_color.trim().into()),
        driver_state: Set("offline".into()),
        kyc_state: Set("documents_pending".into()),
        is_suspended: Set(false),
        final_approved_at: Set(None),
        current_subscription_id: Set(None),
        active_h3_cell_8: Set(None),
        queue_joined_at: Set(None),
        last_cell_changed_at: Set(None),
        last_assigned_at: Set(None),
        break_state: Set("none".into()),
        break_kind: Set(None),
        heartbeat_at: Set(None),
        created_at: Set(now.clone()),
        updated_at: Set(now),
    }
    .insert(&tx)
    .await
    .map_err(|error| {
        StandardError::Conflict(format!("driver registration profile write failed: {error}"))
    })?;
    tx.commit().await.map_err(|error| {
        StandardError::InternalServerError(format!("commit driver registration: {error}"))
    })?;
    security::record_auth_event(
        &ctx,
        &headers,
        Some(&user_id),
        "driver_registered",
        serde_json::json!({}),
    )
    .await?;
    Ok(Json(envelope(
        issue_pair(&ctx, &user_id, "driver", &body.gender, 0, 0)
            .await?
            .response,
    )))
}

pub async fn login(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<LoginRequest>,
) -> Result<impl IntoResponse, StandardError> {
    security::enforce_rate_limit(
        &ctx,
        &headers,
        "login:identifier",
        &body.identifier,
        5,
        Duration::from_secs(60),
    )
    .await?;
    security::enforce_rate_limit(
        &ctx,
        &headers,
        "login:ip",
        &security::client_ip(&headers),
        60,
        Duration::from_secs(3600),
    )
    .await?;
    let user = find_user_by_identifier(&ctx, &body.identifier).await?;
    if user.status != "active"
        || !verify_password(&body.password, &user.password_hash).map_err(|error| {
            StandardError::InternalServerError(format!("verify password: {error}"))
        })?
    {
        return Err(StandardError::Unauthorized("invalid credentials".into()));
    }
    security::record_auth_event(
        &ctx,
        &headers,
        Some(&user.id),
        "login_succeeded",
        serde_json::json!({}),
    )
    .await?;
    Ok(Json(envelope(
        issue_pair(
            &ctx,
            &user.id,
            &user.role,
            &user.gender,
            user.token_version as u32,
            user.permissions_mask,
        )
        .await?
        .response,
    )))
}

pub async fn refresh_token(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<RefreshRequest>,
) -> Result<impl IntoResponse, StandardError> {
    let claims = verify_refresh_token(&security::jwt_secret()?, &body.refresh_token)
        .map_err(|_| StandardError::Unauthorized("invalid refresh token".into()))?;
    security::enforce_rate_limit(
        &ctx,
        &headers,
        "refresh:user",
        &claims.sub,
        30,
        Duration::from_secs(60),
    )
    .await?;
    let stored = refresh_tokens::Entity::find()
        .filter(refresh_tokens::Column::TokenHash.eq(security::token_hash(&body.refresh_token)))
        .one(&ctx.db)
        .await
        .map_err(|error| {
            StandardError::InternalServerError(format!("find refresh token: {error}"))
        })?
        .filter(|token| token.revoked_at.is_none() && token.expires_at > Utc::now().naive_utc())
        .ok_or_else(|| StandardError::Unauthorized("invalid refresh token".into()))?;
    let user = users::Entity::find_by_id(&claims.sub)
        .one(&ctx.db)
        .await
        .map_err(|error| StandardError::InternalServerError(format!("find refresh user: {error}")))?
        .filter(|user| user.status == "active" && user.token_version == claims.token_version as i64)
        .ok_or_else(|| StandardError::Unauthorized("refresh session is no longer active".into()))?;
    let issued = issue_pair(
        &ctx,
        &user.id,
        &user.role,
        &user.gender,
        user.token_version as u32,
        user.permissions_mask,
    )
    .await?;
    let mut stored = stored.into_active_model();
    stored.revoked_at = Set(Some(Utc::now().naive_utc()));
    stored.replaced_by_token_id = Set(Some(issued.refresh_token_id));
    stored.update(&ctx.db).await.map_err(|error| {
        StandardError::InternalServerError(format!("rotate refresh token: {error}"))
    })?;
    security::record_auth_event(
        &ctx,
        &headers,
        Some(&user.id),
        "refresh_rotated",
        serde_json::json!({}),
    )
    .await?;
    Ok(Json(envelope(issued.response)))
}

pub async fn logout(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<LogoutRequest>,
) -> Result<impl IntoResponse, StandardError> {
    let session = security::authenticated_user(&ctx, &headers).await?;
    let stored = refresh_tokens::Entity::find()
        .filter(refresh_tokens::Column::TokenHash.eq(security::token_hash(&body.refresh_token)))
        .one(&ctx.db)
        .await
        .map_err(|error| StandardError::InternalServerError(format!("find logout token: {error}")))?
        .filter(|token| token.user_id == session.id && token.revoked_at.is_none())
        .ok_or_else(|| StandardError::Unauthorized("invalid refresh token".into()))?;
    let mut stored = stored.into_active_model();
    stored.revoked_at = Set(Some(Utc::now().naive_utc()));
    stored.update(&ctx.db).await.map_err(|error| {
        StandardError::InternalServerError(format!("revoke logout token: {error}"))
    })?;
    security::record_auth_event(
        &ctx,
        &headers,
        Some(&session.id),
        "logout",
        serde_json::json!({}),
    )
    .await?;
    Ok(Json(envelope(serde_json::json!({}))))
}

pub async fn request_password_reset(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<PasswordResetRequest>,
) -> Result<impl IntoResponse, StandardError> {
    security::enforce_rate_limit(
        &ctx,
        &headers,
        "password-reset:identifier",
        &body.email,
        3,
        Duration::from_secs(3600),
    )
    .await?;
    security::issue_password_reset(&ctx, &headers, &body.email).await?;
    Ok(Json(envelope(serde_json::json!({}))))
}

pub async fn confirm_password_reset(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    Json(body): Json<PasswordResetConfirmRequest>,
) -> Result<impl IntoResponse, StandardError> {
    if body.password != body.password_confirm {
        return Err(StandardError::BadRequest("passwords do not match".into()));
    }
    security::consume_password_reset(&ctx, &headers, &body.token, &body.password).await?;
    Ok(Json(envelope(serde_json::json!({}))))
}

pub async fn get_session(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    let user = security::authenticated_user(&ctx, &headers).await?;
    Ok(Json(envelope(AuthSession {
        user_id: user.id,
        role: user.role,
        gender: user.gender,
        token_version: user.token_version,
        permissions_mask: user.permissions_mask,
    })))
}

#[cfg(test)]
mod tests {
    use super::AuthSession;

    #[test]
    fn admin_session_serializes_permissions_mask_for_permission_aware_clients() {
        let session = AuthSession {
            user_id: "admin-1".into(),
            role: "admin".into(),
            gender: "female".into(),
            token_version: 4,
            permissions_mask: 4096,
        };
        let json = serde_json::to_value(session).expect("session serializes");
        assert_eq!(json["permissions_mask"], 4096);
    }
}
