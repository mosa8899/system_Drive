//! Domain module — Phase 1 stub. Placeholder for shared domain models,
//! utilities, and business rule aggregations (e.g. gender+vehicle
//! classification, pricing formula, queue key construction).

pub(crate) mod direct_p2p_customer_account_suspension_policy;
pub(crate) mod direct_p2p_customer_violation_points_policy;
pub(crate) mod direct_p2p_dispute_creation_and_retention_policy;
pub(crate) mod direct_p2p_dispute_management_policy;
pub(crate) mod direct_p2p_payment_event_projection_policy;
pub(crate) mod direct_p2p_payment_handshake_and_dispute_policy;
pub(crate) mod direct_p2p_payment_handshake_timeout_policy;
pub(crate) mod direct_p2p_payment_handshake_validation_policy;
pub(crate) mod dispatch_matching_and_offer_timeout_policy;
pub(crate) mod dispatch_offer_accept_decline_policy;
pub(crate) mod dispatch_offer_timeout_and_stale_matching_recovery_policy;
pub(crate) mod driver_dispatch_eligibility_policy;
pub mod driver_kyc_lifecycle_policy;
pub(crate) mod driver_location_and_h3_cell_movement_policy;
pub(crate) mod driver_presence_status_and_heartbeat_policy;
pub(crate) mod driver_subscription_day_credits_and_activation_policy;
pub(crate) mod driver_subscription_exemptions_discounts;
pub(crate) mod driver_vehicle_change_and_kyc_reset_policy;
pub(crate) mod subscription_plan_catalog_policy;
pub(crate) mod trip_cancellation_policy;
pub(crate) mod trip_conversation_membership_and_lifecycle;
pub mod trip_conversation_service;
pub(crate) mod trip_creation_and_price_snapshot_policy;
pub(crate) mod trip_lifecycle_stage_transition_policy;
pub(crate) mod trip_message_aes_gcm_encryption;
pub mod vehicle_catalog_pricing_and_estimation;
