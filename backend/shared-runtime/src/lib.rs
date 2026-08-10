//! shared-runtime: cross-cutting helpers shared by backend controllers and
//! workers. Phase 1 exposes password hashing (Argon2id), JWT issue/verify,
//! and a constant-time token comparison helper. No business logic here.

pub mod password;
pub mod secrets;
pub mod token;

pub use password::{hash_password, verify_password, PasswordError};
pub use token::{
    issue_access_token, issue_refresh_token, ttl_seconds_from_exp, verify_access_token,
    verify_refresh_token, JwtConfig, TokenClaims, TokenError,
};
