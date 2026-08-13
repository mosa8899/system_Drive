//! Controller-visible error type. All REST handlers in this crate return
//! `Result<impl IntoResponse, StandardError>`.
use axum::response::Response;
use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum StandardError {
    #[error("{0}")]
    InternalServerError(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    NotFoundCode(String),
    #[error("{0}")]
    BadRequest(String),
    #[error("{0}")]
    BadRequestCode(String),
    #[error("{0}")]
    Unauthorized(String),
    #[error("{0}")]
    Forbidden(String),
    #[error("{0}")]
    ForbiddenCode(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{code}")]
    TooManyRequests {
        code: String,
        retry_after_seconds: u64,
    },
    #[error("{0}")]
    Configuration(String),
    #[error("invalid websocket payload")]
    WebSocketInvalidPayload,
}

impl From<loco_rs::Error> for StandardError {
    fn from(value: loco_rs::Error) -> Self {
        match value {
            loco_rs::Error::NotFound => Self::NotFound("not found".into()),
            loco_rs::Error::Unauthorized(msg) => Self::Unauthorized(msg),
            loco_rs::Error::BadRequest(msg) => Self::BadRequest(msg),
            _ => Self::InternalServerError(format!("{value}")),
        }
    }
}

#[derive(Serialize)]
struct ErrorResponse {
    error: ErrorPayload,
}

#[derive(Serialize)]
struct ErrorPayload {
    code: String,
    message: String,
    retryable: bool,
    request_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    fields: Option<serde_json::Value>,
}

fn error_response(
    code: &str,
    message: &str,
    retryable: bool,
    status: axum::http::StatusCode,
    retry_after_seconds: Option<u64>,
) -> Response {
    let body = serde_json::to_string(&ErrorResponse {
        error: ErrorPayload {
            code: code.to_string(),
            message: message.to_string(),
            retryable,
            request_id: String::new(),
            fields: None,
        },
    })
    .unwrap_or_else(|_| r#"{"error":{"code":"ERR_INTERNAL","message":"internal error","retryable":false,"request_id":""}}"#.to_string());

    let mut response = Response::builder()
        .status(status)
        .header("content-type", "application/json");
    if let Some(seconds) = retry_after_seconds {
        response = response.header("retry-after", seconds.to_string());
    }
    response.body(axum::body::Body::from(body)).unwrap()
}

impl axum::response::IntoResponse for StandardError {
    fn into_response(self) -> Response {
        let (code, message, retryable, status, retry_after_seconds) = match &self {
            Self::InternalServerError(msg) => {
                tracing::error!(error.msg = %msg, "StandardError::InternalServerError");
                (
                    "ERR_INTERNAL",
                    "internal server error",
                    false,
                    axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                    None,
                )
            }
            Self::NotFound(msg) => {
                tracing::warn!(error.msg = %msg, "StandardError::NotFound");
                (
                    "ERR_NOT_FOUND",
                    msg.as_str(),
                    false,
                    axum::http::StatusCode::NOT_FOUND,
                    None,
                )
            }
            Self::NotFoundCode(code) => (
                code.as_str(),
                "requested resource is not available",
                false,
                axum::http::StatusCode::NOT_FOUND,
                None,
            ),
            Self::BadRequest(msg) => {
                tracing::warn!(error.msg = %msg, "StandardError::BadRequest");
                (
                    "ERR_VALIDATION_FAILED",
                    msg.as_str(),
                    false,
                    axum::http::StatusCode::BAD_REQUEST,
                    None,
                )
            }
            Self::BadRequestCode(code) => (
                code.as_str(),
                "request validation failed",
                false,
                axum::http::StatusCode::BAD_REQUEST,
                None,
            ),
            Self::Unauthorized(msg) => {
                tracing::warn!(error.msg = %msg, "StandardError::Unauthorized");
                (
                    "ERR_AUTH_INVALID_CREDENTIALS",
                    msg.as_str(),
                    false,
                    axum::http::StatusCode::UNAUTHORIZED,
                    None,
                )
            }
            Self::Forbidden(msg) => {
                tracing::warn!(error.msg = %msg, "StandardError::Forbidden");
                (
                    "ERR_INSUFFICIENT_PERMISSIONS",
                    "insufficient permissions",
                    false,
                    axum::http::StatusCode::FORBIDDEN,
                    None,
                )
            }
            Self::ForbiddenCode(code) => (
                code.as_str(),
                "request is not permitted for this conversation",
                false,
                axum::http::StatusCode::FORBIDDEN,
                None,
            ),
            Self::Conflict(code) => (
                code.as_str(),
                "request conflicts with existing state",
                false,
                axum::http::StatusCode::CONFLICT,
                None,
            ),
            Self::TooManyRequests {
                code,
                retry_after_seconds,
            } => (
                code.as_str(),
                "too many requests; retry later",
                true,
                axum::http::StatusCode::TOO_MANY_REQUESTS,
                Some(*retry_after_seconds),
            ),
            Self::Configuration(msg) => {
                tracing::error!(error.msg = %msg, "StandardError::Configuration");
                (
                    "ERR_SMTP_CONFIGURATION_INVALID",
                    "mail delivery is unavailable",
                    false,
                    axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                    None,
                )
            }
            Self::WebSocketInvalidPayload => (
                "ERR_WS_INVALID_PAYLOAD",
                "invalid websocket payload",
                false,
                axum::http::StatusCode::BAD_REQUEST,
                None,
            ),
        };
        error_response(code, message, retryable, status, retry_after_seconds)
    }
}
