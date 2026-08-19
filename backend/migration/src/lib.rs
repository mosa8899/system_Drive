//! SeaORM migrations for system-drive-backend. Phased: phase 1 covers
//! identity/auth, system settings, break policies, and recovery metadata.
pub use sea_orm_migration::prelude::*;

mod m01_identity_auth;
mod m02_settings_break_policies_recovery;
mod m03_password_reset_tokens;
mod m04_identity_constraints_and_driver_kyc;
mod m05_vehicle_catalog_and_pricing;
mod m06_trips_dispatch_and_tracking;
mod m07_conversations_payments_and_disputes;
mod m08_subscriptions_and_mypay;
mod m09_support_panic_and_files;
mod m10_notifications_jobs_and_operations;
mod m11_direct_p2p_payment_operations;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m01_identity_auth::Migration),
            Box::new(m02_settings_break_policies_recovery::Migration),
            Box::new(m03_password_reset_tokens::Migration),
            Box::new(m04_identity_constraints_and_driver_kyc::Migration),
            Box::new(m05_vehicle_catalog_and_pricing::Migration),
            Box::new(m06_trips_dispatch_and_tracking::Migration),
            Box::new(m07_conversations_payments_and_disputes::Migration),
            Box::new(m08_subscriptions_and_mypay::Migration),
            Box::new(m09_support_panic_and_files::Migration),
            Box::new(m10_notifications_jobs_and_operations::Migration),
            Box::new(m11_direct_p2p_payment_operations::Migration),
        ]
    }
}
