//! Shared security workflows for the phase-one authentication endpoints.
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use axum::http::HeaderMap;
use chrono::{Duration as ChronoDuration, Utc};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use loco_rs::app::AppContext;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, Set, TransactionTrait,
};
use serde_json::json;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use system_drive_shared_runtime::{hash_password, verify_access_token};

use super::super::error::StandardError;
use crate::models::_entities::{auth_audit_log, password_reset_tokens, refresh_tokens, users};

const PASSWORD_RESET_TTL_MINUTES: i64 = 30;
static AUTH_RATE_WINDOWS: OnceLock<Mutex<HashMap<String, VecDeque<Instant>>>> = OnceLock::new();

#[derive(Clone)]
pub(crate) struct AuthenticatedUser {
    pub id: String,
    pub role: String,
    pub gender: String,
    pub token_version: i64,
    pub permissions_mask: i64,
}

const SUPER_ADMIN_FULL_MASK: i64 = 32_767;
pub(crate) fn has_admin_permission(role: &str, permissions_mask: i64, permission: i64) -> bool {
    role == "super_admin"
        || (matches!(
            role,
            "admin" | "analyst" | "support_agent" | "fleet_operator"
        ) && permissions_mask & permission == permission
            && permissions_mask != SUPER_ADMIN_FULL_MASK)
}

pub(super) fn jwt_secret() -> Result<String, StandardError> {
    std::env::var("JWT_SECRET")
        .ok()
        .filter(|secret| secret.len() >= 32)
        .ok_or_else(|| {
            StandardError::InternalServerError("JWT_SECRET must be at least 32 characters".into())
        })
}

pub(super) fn token_hash(raw: &str) -> String {
    hex::encode(Sha256::digest(raw.as_bytes()))
}

pub(super) fn client_ip(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .or_else(|| headers.get("x-real-ip"))
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("unknown")
        .to_string()
}

fn user_agent(headers: &HeaderMap) -> String {
    headers
        .get("user-agent")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .chars()
        .take(255)
        .collect()
}

pub(super) async fn record_auth_event(
    ctx: &AppContext,
    headers: &HeaderMap,
    user_id: Option<&str>,
    action: &str,
    payload: serde_json::Value,
) -> Result<(), StandardError> {
    auth_audit_log::ActiveModel {
        user_id: Set(user_id.map(str::to_string)),
        action: Set(action.to_string()),
        ip_address: Set(client_ip(headers)),
        user_agent: Set(user_agent(headers)),
        request_id: Set(Uuid::new_v4().to_string()),
        payload_json: Set(payload.to_string()),
        created_at: Set(Utc::now().naive_utc()),
        ..Default::default()
    }
    .insert(&ctx.db)
    .await
    .map_err(|error| StandardError::InternalServerError(format!("record auth audit: {error}")))?;
    Ok(())
}

pub(super) async fn enforce_rate_limit(
    ctx: &AppContext,
    headers: &HeaderMap,
    scope: &str,
    subject: &str,
    max_attempts: usize,
    period: Duration,
) -> Result<(), StandardError> {
    let now = Instant::now();
    let key = format!("{scope}:{subject}");
    let state = AUTH_RATE_WINDOWS.get_or_init(|| Mutex::new(HashMap::new()));
    let retry_after_seconds = {
        let mut windows = state
            .lock()
            .map_err(|_| StandardError::InternalServerError("auth rate limiter poisoned".into()))?;
        let window = windows.entry(key).or_default();
        while window
            .front()
            .is_some_and(|started| now.duration_since(*started) >= period)
        {
            window.pop_front();
        }
        if window.len() >= max_attempts {
            window
                .front()
                .map(|oldest| period.saturating_sub(now.duration_since(*oldest)))
                .unwrap_or(period)
                .as_secs()
                .max(1)
        } else {
            window.push_back(now);
            0
        }
    };

    if retry_after_seconds == 0 {
        return Ok(());
    }

    record_auth_event(
        ctx,
        headers,
        None,
        "auth_throttled",
        json!({ "scope": scope }),
    )
    .await?;
    Err(StandardError::TooManyRequests {
        code: "ERR_AUTH_THROTTLED".into(),
        retry_after_seconds,
    })
}

pub(crate) async fn authenticated_user(
    ctx: &AppContext,
    headers: &HeaderMap,
) -> Result<AuthenticatedUser, StandardError> {
    let token = headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or_else(|| StandardError::Unauthorized("missing bearer token".into()))?;
    let claims = verify_access_token(&jwt_secret()?, token)
        .map_err(|_| StandardError::Unauthorized("invalid bearer token".into()))?;
    let user = users::Entity::find_by_id(&claims.sub)
        .one(&ctx.db)
        .await
        .map_err(|error| StandardError::InternalServerError(format!("find bearer user: {error}")))?
        .ok_or_else(|| StandardError::Unauthorized("user not found".into()))?;

    if user.status != "active" || user.token_version != claims.token_version as i64 {
        return Err(StandardError::Unauthorized(
            "session is no longer active".into(),
        ));
    }

    Ok(AuthenticatedUser {
        id: user.id,
        role: user.role,
        gender: user.gender,
        token_version: user.token_version,
        permissions_mask: user.permissions_mask,
    })
}

/// Re-check a live WebSocket session against durable user status and token
/// version so administrative suspension reaches already-open connections.
pub(crate) async fn session_is_active(ctx: &AppContext, actor: &AuthenticatedUser) -> bool {
    users::Entity::find_by_id(&actor.id)
        .one(&ctx.db)
        .await
        .ok()
        .flatten()
        .is_some_and(|user| user.status == "active" && user.token_version == actor.token_version)
}

pub(crate) async fn require_admin_permission(
    ctx: &AppContext,
    headers: &HeaderMap,
    permission: i64,
) -> Result<AuthenticatedUser, StandardError> {
    let user = authenticated_user(ctx, headers).await?;
    if has_admin_permission(&user.role, user.permissions_mask, permission) {
        return Ok(user);
    }
    Err(StandardError::Forbidden(
        "administrative permission required".into(),
    ))
}

async fn send_password_reset_email(email: &str, raw_token: &str) -> Result<(), StandardError> {
    let host = std::env::var("SMTP_HOST")
        .map_err(|_| StandardError::Configuration("SMTP_HOST is required".into()))?;
    let username = std::env::var("SMTP_USERNAME")
        .map_err(|_| StandardError::Configuration("SMTP_USERNAME is required".into()))?;
    let password = std::env::var("SMTP_PASSWORD")
        .map_err(|_| StandardError::Configuration("SMTP_PASSWORD is required".into()))?;
    let from = std::env::var("SMTP_FROM")
        .map_err(|_| StandardError::Configuration("SMTP_FROM is required".into()))?;
    let reset_url = std::env::var("PASSWORD_RESET_URL")
        .map_err(|_| StandardError::Configuration("PASSWORD_RESET_URL is required".into()))?;

    let mail = Message::builder()
        .from(from.parse().map_err(|error| StandardError::Configuration(format!("invalid SMTP_FROM: {error}")))?)
        .to(email.parse().map_err(|error| StandardError::Configuration(format!("invalid reset recipient: {error}")))?)
        .subject("Password reset")
        .body(format!("Open this link to reset your password: {reset_url}?token={raw_token}\nThis link expires in 30 minutes."))
        .map_err(|error| StandardError::Configuration(format!("build reset email: {error}")))?;
    let transport = AsyncSmtpTransport::<Tokio1Executor>::relay(&host)
        .map_err(|error| StandardError::Configuration(format!("configure SMTP relay: {error}")))?
        .credentials(Credentials::new(username, password))
        .build();
    transport.send(mail).await.map_err(|error| {
        StandardError::InternalServerError(format!("send password reset email: {error}"))
    })?;
    Ok(())
}

pub(super) async fn issue_password_reset(
    ctx: &AppContext,
    headers: &HeaderMap,
    email: &str,
) -> Result<(), StandardError> {
    let Some(user) = users::Entity::find()
        .filter(users::Column::Email.eq(email))
        .one(&ctx.db)
        .await
        .map_err(|error| StandardError::InternalServerError(format!("find reset user: {error}")))?
    else {
        return Ok(());
    };

    let raw_token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let now = Utc::now().naive_utc();
    let reset_id = Uuid::new_v4().to_string();
    password_reset_tokens::ActiveModel {
        id: Set(reset_id.clone()),
        user_id: Set(user.id.clone()),
        token_hash: Set(token_hash(&raw_token)),
        expires_at: Set(now + ChronoDuration::minutes(PASSWORD_RESET_TTL_MINUTES)),
        used_at: Set(None),
        created_at: Set(now),
    }
    .insert(&ctx.db)
    .await
    .map_err(|error| {
        StandardError::InternalServerError(format!("create password reset token: {error}"))
    })?;

    if let Err(error) = send_password_reset_email(&user.email, &raw_token).await {
        password_reset_tokens::ActiveModel {
            id: Set(reset_id),
            used_at: Set(Some(Utc::now().naive_utc())),
            ..Default::default()
        }
        .update(&ctx.db)
        .await
        .map_err(|update_error| {
            StandardError::InternalServerError(format!(
                "revoke undelivered reset token: {update_error}"
            ))
        })?;
        return Err(error);
    }
    record_auth_event(
        ctx,
        headers,
        Some(&user.id),
        "password_reset_requested",
        json!({}),
    )
    .await
}

pub(super) async fn consume_password_reset(
    ctx: &AppContext,
    headers: &HeaderMap,
    raw_token: &str,
    password: &str,
) -> Result<(), StandardError> {
    let transaction = ctx.db.begin().await.map_err(|error| {
        StandardError::InternalServerError(format!("begin password reset: {error}"))
    })?;
    let reset = password_reset_tokens::Entity::find()
        .filter(password_reset_tokens::Column::TokenHash.eq(token_hash(raw_token)))
        .one(&transaction)
        .await
        .map_err(|error| {
            StandardError::InternalServerError(format!("find password reset token: {error}"))
        })?
        .filter(|token| token.used_at.is_none() && token.expires_at > Utc::now().naive_utc())
        .ok_or_else(|| {
            StandardError::Unauthorized("invalid or expired password reset token".into())
        })?;
    let user = users::Entity::find_by_id(&reset.user_id)
        .one(&transaction)
        .await
        .map_err(|error| StandardError::InternalServerError(format!("find reset user: {error}")))?
        .ok_or_else(|| StandardError::Unauthorized("password reset user not found".into()))?;
    let reset_user_id = reset.user_id.clone();
    let mut token = reset.into_active_model();
    token.used_at = Set(Some(Utc::now().naive_utc()));
    token.update(&transaction).await.map_err(|error| {
        StandardError::InternalServerError(format!("consume password reset token: {error}"))
    })?;
    let mut user = user.into_active_model();
    user.password_hash = Set(hash_password(password).map_err(|error| {
        StandardError::InternalServerError(format!("hash reset password: {error}"))
    })?);
    user.token_version = Set(user.token_version.take().unwrap_or_default() + 1);
    user.updated_at = Set(Utc::now().naive_utc());
    user.update(&transaction).await.map_err(|error| {
        StandardError::InternalServerError(format!("update reset password: {error}"))
    })?;
    refresh_tokens::Entity::update_many()
        .col_expr(
            refresh_tokens::Column::RevokedAt,
            sea_orm::sea_query::Expr::value(Utc::now().naive_utc()),
        )
        .filter(refresh_tokens::Column::UserId.eq(&reset_user_id))
        .exec(&transaction)
        .await
        .map_err(|error| {
            StandardError::InternalServerError(format!("revoke reset sessions: {error}"))
        })?;
    transaction.commit().await.map_err(|error| {
        StandardError::InternalServerError(format!("commit password reset: {error}"))
    })?;
    record_auth_event(
        ctx,
        headers,
        Some(&reset_user_id),
        "password_reset_completed",
        json!({}),
    )
    .await
}

#[cfg(test)]
mod authorization_tests {
    use super::has_admin_permission;

    #[test]
    fn only_administrative_roles_with_the_required_bit_are_authorized() {
        assert!(!has_admin_permission("customer", 32, 32));
        assert!(!has_admin_permission("admin", 0, 32));
        assert!(has_admin_permission("admin", 32, 32));
        assert!(has_admin_permission("super_admin", 0, 32));
    }
}
