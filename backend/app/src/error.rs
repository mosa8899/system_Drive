use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use uuid::Uuid;

use ride_backend_runtime::security::{jwt::JwtError, password::PasswordError};

use crate::views::auth::ApiErrorEnvelope;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("database error")]
    Database(#[from] sea_orm::DbErr),
    #[error("jwt error")]
    Jwt(#[from] JwtError),
    #[error("password error")]
    Password(#[from] PasswordError),
    #[error("invalid credentials")]
    InvalidCredentials,
    #[error("invalid token")]
    InvalidToken,
    #[error("token expired")]
    TokenExpired,
    #[error("user disabled")]
    UserDisabled,
    #[error("internal error")]
    Internal(String),
}

impl AppError {
    pub fn invalid_credentials() -> Self {
        Self::InvalidCredentials
    }

    pub fn invalid_token() -> Self {
        Self::InvalidToken
    }

    pub fn token_expired() -> Self {
        Self::TokenExpired
    }

    pub fn user_disabled() -> Self {
        Self::UserDisabled
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::Internal(message.into())
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code, message, retryable) = match self {
            AppError::InvalidCredentials => (
                StatusCode::UNAUTHORIZED,
                "ERR_AUTH_INVALID_CREDENTIALS",
                "Invalid email or password.",
                false,
            ),
            AppError::InvalidToken => (
                StatusCode::UNAUTHORIZED,
                "ERR_TOKEN_INVALID",
                "The authentication token is invalid.",
                false,
            ),
            AppError::TokenExpired => (
                StatusCode::UNAUTHORIZED,
                "ERR_TOKEN_EXPIRED",
                "The authentication token has expired.",
                true,
            ),
            AppError::UserDisabled => (
                StatusCode::FORBIDDEN,
                "ERR_USER_DISABLED",
                "The account is disabled.",
                false,
            ),
            AppError::Database(_) | AppError::Jwt(_) | AppError::Password(_) | AppError::Internal(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "An unexpected error occurred.",
                true,
            ),
        };

        let error = ApiErrorEnvelope {
            error: crate::views::auth::ApiError {
                code: code.to_string(),
                message: message.to_string(),
                fields: serde_json::Map::new(),
                retryable,
                request_id: Uuid::new_v4().to_string(),
            },
        };

        (status, Json(error)).into_response()
    }
}
