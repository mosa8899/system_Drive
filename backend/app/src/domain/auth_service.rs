use chrono::{Duration, Utc};
use loco_rs::{app::AppContext, config::JWT};
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use ride_backend_entity::{refresh_tokens, users};
use ride_backend_runtime::{
    security::{
        jwt::{build_claims, encode_token},
        password::verify_password,
    },
};

use crate::{
    error::AppError,
    views::auth::{LoginRequest, LoginResponse, LogoutRequest, RefreshRequest, RefreshResponse, PublicUser},
};

pub async fn login(ctx: &AppContext, payload: LoginRequest) -> Result<LoginResponse, AppError> {
    let email = payload.email.trim().to_lowercase();
    let user = users::Entity::find()
        .filter(users::Column::Email.eq(email))
        .one(&ctx.db)
        .await?
        .ok_or_else(AppError::invalid_credentials)?;

    if !user.is_active {
        return Err(AppError::user_disabled());
    }

    let verified = verify_password(&payload.password, &user.password_hash)?;
    if !verified {
        return Err(AppError::invalid_credentials());
    }

    let jwt = ctx
        .config
        .get_jwt_config()
        .map_err(|_| AppError::internal("missing JWT configuration"))?;
    let access_token = issue_access_token(&user, jwt)?;
    let refresh_token = Uuid::new_v4().to_string();
    let refresh_token_hash = hash_token(&refresh_token);
    let now = Utc::now();

    let refresh_active = refresh_tokens::ActiveModel {
        id: sea_orm::Set(Uuid::new_v4()),
        user_id: sea_orm::Set(user.id),
        token_hash: sea_orm::Set(refresh_token_hash),
        expires_at: sea_orm::Set(now + Duration::days(30)),
        revoked_at: sea_orm::Set(None),
        created_at: sea_orm::Set(now),
    };

    refresh_active.insert(&ctx.db).await?;

    Ok(LoginResponse {
        access_token,
        refresh_token,
        token_type: "Bearer".to_string(),
        expires_in: jwt.expiration as i64,
        user: PublicUser::from(user),
    })
}

pub async fn refresh(ctx: &AppContext, payload: RefreshRequest) -> Result<RefreshResponse, AppError> {
    let token_hash = hash_token(&payload.refresh_token);
    let refresh = refresh_tokens::Entity::find()
        .filter(refresh_tokens::Column::TokenHash.eq(token_hash))
        .one(&ctx.db)
        .await?
        .ok_or_else(AppError::invalid_token)?;

    if refresh.revoked_at.is_some() || refresh.expires_at < Utc::now() {
        return Err(AppError::token_expired());
    }

    let user = users::Entity::find_by_id(refresh.user_id)
        .one(&ctx.db)
        .await?
        .ok_or_else(AppError::invalid_token)?;

    if !user.is_active {
        return Err(AppError::user_disabled());
    }

    let jwt = ctx
        .config
        .get_jwt_config()
        .map_err(|_| AppError::internal("missing JWT configuration"))?;
    let access_token = issue_access_token(&user, jwt)?;

    Ok(RefreshResponse {
        access_token,
        token_type: "Bearer".to_string(),
        expires_in: jwt.expiration,
    })
}

pub async fn logout(ctx: &AppContext, payload: LogoutRequest) -> Result<(), AppError> {
    let token_hash = hash_token(&payload.refresh_token);
    let refresh = refresh_tokens::Entity::find()
        .filter(refresh_tokens::Column::TokenHash.eq(token_hash))
        .one(&ctx.db)
        .await?
        .ok_or_else(AppError::invalid_token)?;

    let mut model: refresh_tokens::ActiveModel = refresh.into();
    model.revoked_at = sea_orm::Set(Some(Utc::now()));
    model.update(&ctx.db).await?;

    Ok(())
}

fn issue_access_token(user: &users::Model, jwt: &JWT) -> Result<String, AppError> {
    let claims = build_claims(
        user.id.to_string(),
        user.role.clone(),
        user.gender.clone(),
        user.token_version,
        jwt.expiration,
    );
    encode_token(&claims, &jwt.secret).map_err(|_| AppError::internal("failed to issue access token"))
}

fn hash_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    hex::encode(digest)
}
