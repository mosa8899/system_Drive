use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JwtClaims {
    pub sub: String,
    pub role: String,
    pub gender: String,
    pub token_version: i32,
    pub iat: i64,
    pub exp: i64,
}

#[derive(Debug, Error)]
pub enum JwtError {
    #[error("jwt encode failed")]
    Encode,
    #[error("jwt decode failed")]
    Decode,
}

pub fn build_claims(sub: String, role: String, gender: String, token_version: i32, expiration_seconds: u64) -> JwtClaims {
    let issued_at = Utc::now().timestamp();
    let expires_at = (Utc::now() + Duration::seconds(expiration_seconds as i64)).timestamp();
    JwtClaims {
        sub,
        role,
        gender,
        token_version,
        iat: issued_at,
        exp: expires_at,
    }
}

pub fn encode_token(claims: &JwtClaims, secret: &str) -> Result<String, JwtError> {
    encode(
        &Header::new(Algorithm::HS256),
        claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|_| JwtError::Encode)
}

pub fn decode_token(token: &str, secret: &str) -> Result<JwtClaims, JwtError> {
    let validation = Validation::new(Algorithm::HS256);
    decode::<JwtClaims>(token, &DecodingKey::from_secret(secret.as_bytes()), &validation)
        .map(|decoded| decoded.claims)
        .map_err(|_| JwtError::Decode)
}

