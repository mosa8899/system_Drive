//! Domain module — Phase 1 stub. Placeholder for shared domain models,
//! utilities, and business rule aggregations (e.g. gender+vehicle
//! classification, pricing formula, queue key construction).

pub mod driver_kyc_lifecycle_policy;
pub(crate) mod dispatch_matching_and_offer_lifecycle_policy;
pub(crate) mod driver_dispatch_eligibility_policy;
pub(crate) mod driver_subscription_day_credits_and_activation_policy;
pub(crate) mod driver_subscription_exemptions_discounts;
pub(crate) mod driver_vehicle_change_and_kyc_reset_policy;
pub(crate) mod subscription_plan_catalog_policy;
pub(crate) mod trip_conversation_membership_and_lifecycle;
pub mod trip_conversation_service;
pub(crate) mod trip_creation_and_price_snapshot_policy;
pub(crate) mod trip_message_aes_gcm_encryption;
pub mod vehicle_catalog_pricing_and_estimation;
