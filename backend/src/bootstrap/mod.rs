//! Loco initializers for seed data and default break-policy inserts.
use loco_rs::app::{AppContext, Initializer};

pub(crate) mod break_policy_defaults;
pub(crate) mod super_admin_seed;

pub struct SuperAdminSeedInitializer;
pub struct BreakPolicyDefaultsInitializer;

#[async_trait::async_trait]
impl Initializer for SuperAdminSeedInitializer {
    fn name(&self) -> String {
        "super-admin-seed".into()
    }
    async fn before_run(&self, ctx: &AppContext) -> loco_rs::Result<()> {
        super_admin_seed::seed_if_absent(&ctx.db)
            .await
            .map_err(|e| loco_rs::Error::Message(format!("super-admin seed: {e}")))?;
        Ok(())
    }
}

#[async_trait::async_trait]
impl Initializer for BreakPolicyDefaultsInitializer {
    fn name(&self) -> String {
        "break-policy-defaults".into()
    }
    async fn before_run(&self, ctx: &AppContext) -> loco_rs::Result<()> {
        break_policy_defaults::insert_defaults(&ctx.db)
            .await
            .map_err(|e| loco_rs::Error::Message(format!("break policy defaults: {e}")))?;
        Ok(())
    }
}
