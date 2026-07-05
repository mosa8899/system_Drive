pub mod m20260704_000001_create_core_auth_and_settings_tables;
pub mod m20260704_000002_seed_super_admin_account;

use sea_orm_migration::prelude::*;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20260704_000001_create_core_auth_and_settings_tables::Migration),
            Box::new(m20260704_000002_seed_super_admin_account::Migration),
        ]
    }
}

