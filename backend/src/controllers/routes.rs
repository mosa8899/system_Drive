use axum::routing::{get, patch, post};
use loco_rs::controller::Routes;

use super::auth;
use super::health;
use super::trip_conversation;
use super::{
    administrative_break_policy_management as break_policies,
    administrative_settings_management as settings,
};

/// All application routes as Loco `Routes` collections.
pub fn all_routes() -> Vec<Routes> {
    vec![
        health_routes(),
        auth_routes(),
        administrative_routes(),
        trip_conversation_routes(),
    ]
}

pub fn trip_conversation_routes() -> Routes {
    Routes::new()
        .add(
            "/api/v1/customer/trips/{trip_id}/conversation",
            get(trip_conversation::customer_get),
        )
        .add(
            "/api/v1/customer/trips/{trip_id}/conversation/messages",
            post(trip_conversation::customer_send),
        )
        .add(
            "/api/v1/driver/trips/{trip_id}/conversation",
            get(trip_conversation::driver_get),
        )
        .add(
            "/api/v1/driver/trips/{trip_id}/conversation/messages",
            post(trip_conversation::driver_send),
        )
        .add("/api/v1/ws", get(trip_conversation::websocket))
}

pub fn health_routes() -> Routes {
    Routes::new()
        .add("/health/live", get(health::live))
        .add("/health/ready", get(health::ready))
}

pub fn auth_routes() -> Routes {
    Routes::new()
        .add(
            "/api/v1/auth/register/customer",
            post(auth::login::register_customer),
        )
        .add(
            "/api/v1/auth/register/driver",
            post(auth::login::register_driver),
        )
        .add("/api/v1/auth/login", post(auth::login::login))
        .add("/api/v1/auth/refresh", post(auth::login::refresh_token))
        .add("/api/v1/auth/logout", post(auth::login::logout))
        .add(
            "/api/v1/auth/password-reset/request",
            post(auth::login::request_password_reset),
        )
        .add(
            "/api/v1/auth/password-reset/confirm",
            post(auth::login::confirm_password_reset),
        )
        .add("/api/v1/auth/session", get(auth::login::get_session))
}

pub fn administrative_routes() -> Routes {
    Routes::new()
        .add("/api/v1/admin/settings", get(settings::list_settings))
        .add("/api/v1/admin/settings", patch(settings::patch_settings))
        .add(
            "/api/v1/admin/break-policies",
            get(break_policies::list_break_policies),
        )
        .add(
            "/api/v1/admin/break-policies",
            post(break_policies::create_break_policy),
        )
        .add(
            "/api/v1/admin/break-policies/{policy_id}",
            patch(break_policies::update_break_policy),
        )
        .add(
            "/api/v1/admin/break-policies/{policy_id}/disable",
            post(break_policies::disable_break_policy),
        )
}
