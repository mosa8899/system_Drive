use axum::routing::{get, patch, post};
use loco_rs::controller::Routes;

use super::auth;
use super::customer_and_driver_support_ticket_operations as support_tickets;
use super::customer_and_driver_trip_operational_actions as trip_operations;
use super::customer_trip_creation as customer_trips;
use super::customer_trip_tracking_and_history as customer_tracking;
use super::driver_dispatch_offers as driver_dispatch;
use super::driver_kyc_profile_management as driver_kyc;
use super::driver_presence_status_and_location as driver_presence;
use super::driver_subscription_day_credits as subscription_day_credits;
use super::driver_trip_tracking_and_history as driver_tracking;
use super::health;
use super::subscription_plan_catalog_management as subscription_plans;
use super::trip_conversation;
use super::vehicle_catalog_pricing;
use super::{
    admin_customer_violation_points_operations as admin_customer_violations,
    admin_direct_p2p_dispute_operations as admin_direct_p2p,
    admin_driver_subscription_exemptions_and_vehicle_resets as admin_subscription_ops,
    administrative_break_policy_management as break_policies,
    administrative_settings_management as settings,
    driver_vehicle_change_requests as driver_vehicle_changes,
};

/// All application routes as Loco `Routes` collections.
pub fn all_routes() -> Vec<Routes> {
    vec![
        health_routes(),
        auth_routes(),
        administrative_routes(),
        trip_conversation_routes(),
        vehicle_catalog_pricing_routes(),
        subscription_plan_routes(),
        driver_kyc_routes(),
        driver_subscription_routes(),
        driver_vehicle_change_routes(),
        direct_p2p_payment_routes(),
        admin_direct_p2p_routes(),
        admin_customer_violation_routes(),
        admin_exemptions_discounts_and_reset_routes(),
        trip_dispatch_routes(),
        trip_tracking_routes(),
        driver_presence_and_location_routes(),
        support_ticket_routes(),
        native_push_device_routes(),
        file_object_routes(),
    ]
}

/// File object upload + signed-access routes (contracts.md §5.6).
pub fn file_object_routes() -> Routes {
    Routes::new()
        .add(
            "/api/v1/files/uploads",
            post(super::file_object_upload_operations::create_upload_intent),
        )
        .add(
            "/api/v1/files/{file_ref}/complete",
            post(super::file_object_upload_operations::complete_upload),
        )
        .add(
            "/api/v1/files/{file_ref}/signed-access",
            post(super::file_object_upload_operations::create_signed_access),
        )
}

/// Shared native-app notification device routes (contracts.md §5.6).
pub fn native_push_device_routes() -> Routes {
    Routes::new()
        .add(
            "/api/v1/me/push-devices",
            post(super::native_push_device_registration::register),
        )
        .add(
            "/api/v1/me/push-devices/{device_id}",
            axum::routing::delete(super::native_push_device_registration::disable),
        )
}

/// Customer and driver owner-only support ticket routes (contracts.md §5.2/§5.3).
pub fn support_ticket_routes() -> Routes {
    Routes::new()
        .add(
            "/api/v1/customer/support-tickets",
            get(support_tickets::customer_list),
        )
        .add(
            "/api/v1/customer/support-tickets",
            post(support_tickets::customer_create),
        )
        .add(
            "/api/v1/customer/support-tickets/{ticket_id}",
            get(support_tickets::customer_get),
        )
        .add(
            "/api/v1/customer/support-tickets/{ticket_id}/messages",
            get(support_tickets::customer_messages),
        )
        .add(
            "/api/v1/customer/support-tickets/{ticket_id}/messages",
            post(support_tickets::customer_reply),
        )
        .add(
            "/api/v1/customer/support-tickets/{ticket_id}/reopen",
            post(support_tickets::customer_reopen),
        )
        .add(
            "/api/v1/driver/support-tickets",
            get(support_tickets::driver_list),
        )
        .add(
            "/api/v1/driver/support-tickets",
            post(support_tickets::driver_create),
        )
        .add(
            "/api/v1/driver/support-tickets/{ticket_id}",
            get(support_tickets::driver_get),
        )
        .add(
            "/api/v1/driver/support-tickets/{ticket_id}/messages",
            get(support_tickets::driver_messages),
        )
        .add(
            "/api/v1/driver/support-tickets/{ticket_id}/messages",
            post(support_tickets::driver_reply),
        )
        .add(
            "/api/v1/driver/support-tickets/{ticket_id}/reopen",
            post(support_tickets::driver_reopen),
        )
}

pub fn trip_dispatch_routes() -> Routes {
    Routes::new()
        .add("/api/v1/customer/trips", post(customer_trips::create))
        .add(
            "/api/v1/driver/dispatch-offers/{offer_id}/accept",
            post(driver_dispatch::accept),
        )
        .add(
            "/api/v1/driver/dispatch-offers/{offer_id}/decline",
            post(driver_dispatch::decline),
        )
}

/// Trip tracking, history, cancellation, and the driver lifecycle surface
/// (contracts.md §5.2/§5.3).
pub fn trip_tracking_routes() -> Routes {
    Routes::new()
        .add(
            "/api/v1/customer/trips/active",
            get(customer_tracking::active),
        )
        .add(
            "/api/v1/customer/trips/history",
            get(customer_tracking::history),
        )
        .add(
            "/api/v1/customer/trips/{trip_id}",
            get(customer_tracking::get),
        )
        .add(
            "/api/v1/customer/trips/{trip_id}/cancel",
            post(customer_tracking::cancel),
        )
        .add(
            "/api/v1/customer/trips/{trip_id}/rating",
            post(trip_operations::create_customer_rating),
        )
        .add(
            "/api/v1/customer/trips/{trip_id}/panic",
            post(trip_operations::create_customer_panic),
        )
        .add("/api/v1/driver/trips/active", get(driver_tracking::active))
        .add(
            "/api/v1/driver/trips/history",
            get(driver_tracking::history),
        )
        .add("/api/v1/driver/trips/{trip_id}", get(driver_tracking::get))
        .add(
            "/api/v1/driver/trips/{trip_id}/arrived",
            post(driver_tracking::arrived),
        )
        .add(
            "/api/v1/driver/trips/{trip_id}/start",
            post(driver_tracking::start),
        )
        .add(
            "/api/v1/driver/trips/{trip_id}/complete",
            post(driver_tracking::complete),
        )
        .add(
            "/api/v1/driver/trips/{trip_id}/panic",
            post(trip_operations::create_driver_panic),
        )
}

/// Direct P2P payment answer routes from the Phase 13 contract.
pub fn direct_p2p_payment_routes() -> Routes {
    Routes::new()
        .add(
            "/api/v1/customer/trips/{trip_id}/payment-answer",
            post(super::direct_p2p_payment_handshake_actions::customer_answer),
        )
        .add(
            "/api/v1/driver/trips/{trip_id}/payment-answer",
            post(super::direct_p2p_payment_handshake_actions::driver_answer),
        )
}

/// Admin Direct P2P dispute and payment-console routes.
pub fn admin_direct_p2p_routes() -> Routes {
    Routes::new()
        .add(
            "/api/v1/admin/disputes",
            get(admin_direct_p2p::list_disputes),
        )
        .add(
            "/api/v1/admin/disputes/{dispute_id}/assign",
            post(admin_direct_p2p::assign_dispute),
        )
        .add(
            "/api/v1/admin/disputes/{dispute_id}/resolve",
            post(admin_direct_p2p::resolve_dispute),
        )
        .add(
            "/api/v1/admin/direct-payments",
            get(admin_direct_p2p::list_direct_payments),
        )
}

/// Admin customer violation and account-state routes.
pub fn admin_customer_violation_routes() -> Routes {
    Routes::new()
        .add(
            "/api/v1/admin/customers/{customer_id}/violations",
            get(admin_customer_violations::list_violations),
        )
        .add(
            "/api/v1/admin/customers/{customer_id}/violations",
            post(admin_customer_violations::increment_violations),
        )
        .add(
            "/api/v1/admin/customers/{customer_id}/suspend",
            post(admin_customer_violations::suspend_customer),
        )
        .add(
            "/api/v1/admin/customers/{customer_id}/reactivate",
            post(admin_customer_violations::reactivate_customer),
        )
        .add(
            "/api/v1/admin/customers/{customer_id}/reset-violation-points",
            post(admin_customer_violations::reset_violations),
        )
}

/// Driver presence transitions + location ingest (contracts.md §5.3).
pub fn driver_presence_and_location_routes() -> Routes {
    Routes::new()
        .add("/api/v1/driver/status", get(driver_presence::status))
        .add(
            "/api/v1/driver/status",
            patch(driver_presence::update_status),
        )
        .add(
            "/api/v1/driver/location",
            post(driver_presence::publish_location),
        )
        .add(
            "/api/v1/driver/location/batch",
            post(driver_presence::publish_batch_location),
        )
}

pub fn driver_subscription_routes() -> Routes {
    Routes::new()
        .add(
            "/api/v1/driver/subscriptions/active",
            get(subscription_day_credits::get_active),
        )
        .add(
            "/api/v1/admin/drivers/{driver_id}/subscription-day-credits",
            post(subscription_day_credits::grant_day_credits),
        )
}

pub fn driver_vehicle_change_routes() -> Routes {
    Routes::new()
        .add(
            "/api/v1/driver/vehicle-change-requests",
            get(driver_vehicle_changes::list),
        )
        .add(
            "/api/v1/driver/vehicle-change-requests",
            post(driver_vehicle_changes::create),
        )
}

pub fn admin_exemptions_discounts_and_reset_routes() -> Routes {
    Routes::new()
        .add(
            "/api/v1/admin/driver-exemptions",
            get(admin_subscription_ops::list_exemptions),
        )
        .add(
            "/api/v1/admin/driver-exemptions",
            post(admin_subscription_ops::grant_exemption),
        )
        .add(
            "/api/v1/admin/driver-exemptions/{exemption_id}/revoke",
            post(admin_subscription_ops::revoke_exemption),
        )
        .add(
            "/api/v1/admin/subscription-discounts",
            get(admin_subscription_ops::list_discounts),
        )
        .add(
            "/api/v1/admin/subscription-discounts",
            post(admin_subscription_ops::grant_discount),
        )
        .add(
            "/api/v1/admin/subscription-discounts/{discount_id}/expire",
            post(admin_subscription_ops::expire_discount),
        )
        .add(
            "/api/v1/admin/vehicle-kyc-reset-requests",
            get(admin_subscription_ops::list_reset_requests),
        )
        .add(
            "/api/v1/admin/vehicle-kyc-reset-requests/{request_id}/review",
            post(admin_subscription_ops::review_reset_request),
        )
        .add(
            "/api/v1/admin/driver-vehicle-history/{driver_id}",
            get(admin_subscription_ops::driver_vehicle_history),
        )
}

pub fn driver_kyc_routes() -> Routes {
    Routes::new()
        .add("/api/v1/driver/profile", get(driver_kyc::get_profile))
        .add("/api/v1/driver/profile", patch(driver_kyc::update_profile))
        .add("/api/v1/driver/documents", get(driver_kyc::list_documents))
        .add(
            "/api/v1/driver/documents",
            post(driver_kyc::upload_document),
        )
        .add("/api/v1/driver/kyc/submit", post(driver_kyc::submit_kyc))
        .add(
            "/api/v1/admin/kyc/review-queue",
            get(driver_kyc::review_queue),
        )
        .add(
            "/api/v1/admin/drivers/{driver_id}/kyc/final-approval",
            post(driver_kyc::approve),
        )
        .add(
            "/api/v1/admin/drivers/{driver_id}/kyc/reject",
            post(driver_kyc::reject),
        )
}

pub fn subscription_plan_routes() -> Routes {
    Routes::new()
        .add(
            "/api/v1/driver/subscriptions/plans",
            get(subscription_plans::list_for_driver),
        )
        .add(
            "/api/v1/admin/subscription-plans",
            get(subscription_plans::list_admin),
        )
        .add(
            "/api/v1/admin/subscription-plans",
            post(subscription_plans::create),
        )
        .add(
            "/api/v1/admin/subscription-plans/{plan_id}",
            patch(subscription_plans::update),
        )
        .add(
            "/api/v1/admin/subscription-plans/{plan_id}/disable",
            post(subscription_plans::disable),
        )
}

pub fn vehicle_catalog_pricing_routes() -> Routes {
    Routes::new()
        .add(
            "/api/v1/customer/trips/estimate",
            post(vehicle_catalog_pricing::estimate_trip),
        )
        .add(
            "/api/v1/admin/vehicle-types",
            get(vehicle_catalog_pricing::list_vehicle_types),
        )
        .add(
            "/api/v1/admin/vehicle-types",
            post(vehicle_catalog_pricing::create_vehicle_type),
        )
        .add(
            "/api/v1/admin/vehicle-types/{vehicle_type_id}",
            patch(vehicle_catalog_pricing::update_vehicle_type),
        )
        .add(
            "/api/v1/admin/vehicle-types/{vehicle_type_id}/disable",
            post(vehicle_catalog_pricing::disable_vehicle_type),
        )
        .add(
            "/api/v1/admin/promotions",
            get(vehicle_catalog_pricing::list_promotions),
        )
        .add(
            "/api/v1/admin/promotions",
            post(vehicle_catalog_pricing::create_promotion),
        )
        .add(
            "/api/v1/admin/promotions/{promotion_id}",
            patch(vehicle_catalog_pricing::update_promotion),
        )
        .add(
            "/api/v1/admin/promotions/{promotion_id}/disable",
            post(vehicle_catalog_pricing::disable_promotion),
        )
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
