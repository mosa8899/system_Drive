//! JWT issue/verify for access and refresh tokens. Claims carry user_id,
//! role, gender, token_version, and token_kind ("access" | "refresh").
//! Token kinds must not be interchangeable.
use chrono::Utc;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum TokenError {
    #[error("jwt error: {0}")]
    Jwt(#[from] jsonwebtoken::errors::Error),
    #[error("invalid token kind")]
    Kind,
    #[error("token version mismatch")]
    Version,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenClaims {
    pub sub: String, // user id
    pub role: String,
    pub gender: String,
    pub token_version: u32,
    pub kind: TokenKind,
    pub iat: i64,
    pub exp: i64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TokenKind {
    Access,
    Refresh,
}

pub struct JwtConfig {
    pub issuer: String,
    pub access_ttl_seconds: i64,
    pub refresh_ttl_seconds: i64,
}

impl Default for JwtConfig {
    fn default() -> Self {
        Self {
            issuer: "system-drive".into(),
            access_ttl_seconds: 3600,
            refresh_ttl_seconds: 60 * 60 * 24 * 30,
        }
    }
}

fn now_exp(ttl: i64) -> (i64, i64) {
    let now = Utc::now().timestamp();
    (now, now + ttl)
}

pub fn issue_access_token(
    secret: &str,
    sub: &str,
    role: &str,
    gender: &str,
    token_version: u32,
    cfg: &JwtConfig,
) -> Result<String, TokenError> {
    let (iat, exp) = now_exp(cfg.access_ttl_seconds);
    let claims = TokenClaims {
        sub: sub.to_string(),
        role: role.to_string(),
        gender: gender.to_string(),
        token_version,
        kind: TokenKind::Access,
        iat,
        exp,
    };
    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(TokenError::Jwt)
}

pub fn issue_refresh_token(
    secret: &str,
    sub: &str,
    role: &str,
    gender: &str,
    token_version: u32,
    cfg: &JwtConfig,
) -> Result<String, TokenError> {
    let (iat, exp) = now_exp(cfg.refresh_ttl_seconds);
    let claims = TokenClaims {
        sub: sub.to_string(),
        role: role.to_string(),
        gender: gender.to_string(),
        token_version,
        kind: TokenKind::Refresh,
        iat,
        exp,
    };
    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(TokenError::Jwt)
}

fn validate(kind: TokenKind) -> Validation {
    let mut v = Validation::new(Algorithm::HS256);
    v.validate_exp = true;
    v.required_spec_claims.insert("exp".to_string());
    _ = kind;
    v
}

pub fn verify_access_token(secret: &str, token: &str) -> Result<TokenClaims, TokenError> {
    let data = decode::<TokenClaims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validate(TokenKind::Access),
    )?;
    if data.claims.kind != TokenKind::Access {
        return Err(TokenError::Kind);
    }
    Ok(data.claims)
}

pub fn verify_refresh_token(secret: &str, token: &str) -> Result<TokenClaims, TokenError> {
    let data = decode::<TokenClaims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validate(TokenKind::Refresh),
    )?;
    if data.claims.kind != TokenKind::Refresh {
        return Err(TokenError::Kind);
    }
    Ok(data.claims)
}

pub fn ttl_seconds_from_exp(exp: i64) -> i64 {
    let now = Utc::now().timestamp();
    (exp - now).max(0)
}
