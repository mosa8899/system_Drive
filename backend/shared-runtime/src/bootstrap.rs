use std::env;

use crate::{
    DEFAULT_SUPER_ADMIN_EMAIL, DEFAULT_SUPER_ADMIN_FULL_NAME, DEFAULT_SUPER_ADMIN_GENDER,
    DEFAULT_SUPER_ADMIN_PASSWORD, DEFAULT_SUPER_ADMIN_ROLE,
};

#[derive(Debug, Clone)]
pub struct SuperAdminSeedProfile {
    pub email: String,
    pub password: String,
    pub full_name: String,
    pub gender: String,
    pub role: String,
}

impl SuperAdminSeedProfile {
    pub fn from_env() -> Self {
        Self {
            email: env::var("SUPER_ADMIN_EMAIL").unwrap_or_else(|_| DEFAULT_SUPER_ADMIN_EMAIL.to_string()),
            password: env::var("SUPER_ADMIN_PASSWORD").unwrap_or_else(|_| DEFAULT_SUPER_ADMIN_PASSWORD.to_string()),
            full_name: env::var("SUPER_ADMIN_FULL_NAME").unwrap_or_else(|_| DEFAULT_SUPER_ADMIN_FULL_NAME.to_string()),
            gender: env::var("SUPER_ADMIN_GENDER").unwrap_or_else(|_| DEFAULT_SUPER_ADMIN_GENDER.to_string()),
            role: env::var("SUPER_ADMIN_ROLE").unwrap_or_else(|_| DEFAULT_SUPER_ADMIN_ROLE.to_string()),
        }
    }
}

