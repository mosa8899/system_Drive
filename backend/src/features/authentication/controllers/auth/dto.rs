use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct RegisterCustomerRequest {
    pub email: String,
    pub phone: String,
    pub gender: String,
    pub password: String,
    pub password_confirm: String,
    pub full_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RegisterDriverRequest {
    pub full_name: String,
    pub birth_date: String,
    pub gender: String,
    pub primary_phone: String,
    pub primary_phone_network: String,
    pub secondary_phone: String,
    pub secondary_phone_network: String,
    pub vehicle_type_id: String,
    pub vehicle_plate_number: String,
    pub vehicle_brand: String,
    pub vehicle_model: String,
    pub vehicle_color: String,
    pub password: String,
    pub password_confirm: String,
    pub email: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub identifier: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

#[derive(Debug, Deserialize)]
pub struct LogoutRequest {
    pub refresh_token: String,
}

#[derive(Debug, Deserialize)]
pub struct PasswordResetRequest {
    pub email: String,
}

#[derive(Debug, Deserialize)]
pub struct PasswordResetConfirmRequest {
    pub token: String,
    pub password: String,
    pub password_confirm: String,
}

#[derive(Debug, Serialize)]
pub struct AuthTokenPairResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: String,
    pub expires_in: i64,
    pub session: AuthSession,
}

#[derive(Debug, Serialize)]
pub struct AuthSession {
    pub user_id: String,
    pub role: String,
    pub gender: String,
    pub token_version: i64,
    pub permissions_mask: i64,
}

#[derive(Debug, Serialize)]
pub struct ApiEnvelope<T> {
    pub data: T,
    pub request_id: String,
}
