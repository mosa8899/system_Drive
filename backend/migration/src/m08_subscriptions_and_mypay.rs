use sea_orm_migration::prelude::*;
#[derive(DeriveMigrationName)]
pub struct Migration;
const UP: &str = r#"
CREATE TABLE subscription_plans (id TEXT PRIMARY KEY NOT NULL, code TEXT NOT NULL UNIQUE, gender TEXT NOT NULL, vehicle_type_id TEXT NOT NULL, duration TEXT NOT NULL, status TEXT NOT NULL, renewal_policy TEXT NOT NULL, created_at DATETIME NOT NULL, updated_at DATETIME NOT NULL, FOREIGN KEY(vehicle_type_id) REFERENCES vehicle_types(id)); CREATE UNIQUE INDEX uq_active_subscription_plan_scope ON subscription_plans(gender,vehicle_type_id,duration) WHERE status='active'; CREATE INDEX idx_subscription_plans_status ON subscription_plans(status);
CREATE TABLE subscription_plan_prices (id TEXT PRIMARY KEY NOT NULL, plan_id TEXT NOT NULL, currency TEXT NOT NULL, amount TEXT NOT NULL, status TEXT NOT NULL, effective_from DATETIME NOT NULL, effective_to DATETIME, created_by_admin_id TEXT, reason TEXT NOT NULL, created_at DATETIME NOT NULL, UNIQUE(plan_id,effective_from), FOREIGN KEY(plan_id) REFERENCES subscription_plans(id)); CREATE INDEX idx_subscription_plan_prices_status ON subscription_plan_prices(status);
CREATE TABLE driver_subscriptions (id TEXT PRIMARY KEY NOT NULL, driver_id TEXT NOT NULL, plan_id TEXT NOT NULL, subscription_state TEXT NOT NULL, starts_at DATETIME, ends_at DATETIME, grace_until DATETIME, checkout_currency TEXT NOT NULL, checkout_amount TEXT NOT NULL, mypay_session_id TEXT, mypay_transaction_ref TEXT, created_at DATETIME NOT NULL, updated_at DATETIME NOT NULL, FOREIGN KEY(driver_id) REFERENCES drivers(id), FOREIGN KEY(plan_id) REFERENCES subscription_plans(id)); CREATE INDEX idx_driver_subscriptions_session ON driver_subscriptions(mypay_session_id); CREATE INDEX idx_driver_subscriptions_state ON driver_subscriptions(driver_id,subscription_state);
CREATE TABLE driver_subscription_exemptions (id TEXT PRIMARY KEY NOT NULL, driver_id TEXT NOT NULL, admin_id TEXT NOT NULL, reason TEXT NOT NULL, starts_at DATETIME NOT NULL, expires_at DATETIME, status TEXT NOT NULL, revoked_at DATETIME, created_at DATETIME NOT NULL, FOREIGN KEY(driver_id) REFERENCES drivers(id)); CREATE UNIQUE INDEX uq_active_driver_exemption ON driver_subscription_exemptions(driver_id) WHERE status='active'; CREATE INDEX idx_driver_exemptions_status ON driver_subscription_exemptions(driver_id,status);
CREATE TABLE driver_subscription_discount_grants (id TEXT PRIMARY KEY NOT NULL, driver_id TEXT, gender TEXT, vehicle_type_id TEXT, plan_id TEXT, admin_id TEXT NOT NULL, discount_type TEXT NOT NULL, discount_value TEXT NOT NULL, reason TEXT NOT NULL, starts_at DATETIME NOT NULL, expires_at DATETIME, status TEXT NOT NULL, created_at DATETIME NOT NULL, FOREIGN KEY(driver_id) REFERENCES drivers(id), FOREIGN KEY(plan_id) REFERENCES subscription_plans(id)); CREATE INDEX idx_discount_grants_driver_status ON driver_subscription_discount_grants(driver_id,status); CREATE INDEX idx_discount_grants_plan_status ON driver_subscription_discount_grants(plan_id,status);
CREATE TABLE subscription_day_credits (id TEXT PRIMARY KEY NOT NULL, driver_id TEXT NOT NULL, trip_id TEXT, days_credited INTEGER NOT NULL, reason TEXT NOT NULL, admin_id TEXT NOT NULL, applied_at DATETIME, applied_subscription_id TEXT, created_at DATETIME NOT NULL, FOREIGN KEY(driver_id) REFERENCES drivers(id), FOREIGN KEY(trip_id) REFERENCES trips(id), FOREIGN KEY(applied_subscription_id) REFERENCES driver_subscriptions(id)); CREATE INDEX idx_day_credits_driver_created ON subscription_day_credits(driver_id,created_at); CREATE INDEX idx_day_credits_subscription ON subscription_day_credits(applied_subscription_id);
CREATE TABLE mypay_transactions (id TEXT PRIMARY KEY NOT NULL, event_id TEXT NOT NULL UNIQUE, driver_subscription_id TEXT NOT NULL, provider_session_id TEXT NOT NULL UNIQUE, provider_reference TEXT NOT NULL UNIQUE, signature_status TEXT NOT NULL, event_type TEXT NOT NULL, payload_json TEXT NOT NULL, processed_at DATETIME, created_at DATETIME NOT NULL, FOREIGN KEY(driver_subscription_id) REFERENCES driver_subscriptions(id));
"#;
const DOWN:&str="DROP TABLE mypay_transactions; DROP TABLE subscription_day_credits; DROP TABLE driver_subscription_discount_grants; DROP TABLE driver_subscription_exemptions; DROP TABLE driver_subscriptions; DROP TABLE subscription_plan_prices; DROP TABLE subscription_plans;";
#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        m.get_connection().execute_unprepared(UP).await?;
        Ok(())
    }
    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        m.get_connection().execute_unprepared(DOWN).await?;
        Ok(())
    }
}
