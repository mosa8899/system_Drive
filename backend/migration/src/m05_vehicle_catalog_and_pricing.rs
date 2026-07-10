use sea_orm_migration::prelude::*;
#[derive(DeriveMigrationName)]
pub struct Migration;
const UP: &str = r#"
CREATE TABLE vehicle_types (id TEXT PRIMARY KEY NOT NULL, code TEXT NOT NULL UNIQUE, title TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'active', sort_order INTEGER NOT NULL DEFAULT 0, created_at DATETIME NOT NULL, updated_at DATETIME NOT NULL); CREATE INDEX idx_vehicle_types_status ON vehicle_types(status);
CREATE TABLE vehicle_type_pricing_cards (id TEXT PRIMARY KEY NOT NULL, vehicle_type_id TEXT NOT NULL, gender TEXT NOT NULL, base_fare TEXT NOT NULL, per_km TEXT NOT NULL, per_minute TEXT NOT NULL, min_fare TEXT NOT NULL, waiting_grace_minutes INTEGER NOT NULL, waiting_per_minute_fare TEXT NOT NULL, currency TEXT NOT NULL, status TEXT NOT NULL, valid_from DATETIME NOT NULL, valid_to DATETIME, created_by_admin_id TEXT, reason TEXT NOT NULL, UNIQUE(vehicle_type_id,gender,valid_from), FOREIGN KEY(vehicle_type_id) REFERENCES vehicle_types(id)); CREATE INDEX idx_pricing_cards_status ON vehicle_type_pricing_cards(status);
CREATE TABLE promotional_discounts (id TEXT PRIMARY KEY NOT NULL, code TEXT NOT NULL UNIQUE, title TEXT NOT NULL, status TEXT NOT NULL, starts_at DATETIME NOT NULL, ends_at DATETIME NOT NULL, discount_type TEXT NOT NULL, discount_value TEXT NOT NULL, currency TEXT, vehicle_type_id TEXT, gender TEXT, created_by_admin_id TEXT, reason TEXT NOT NULL, created_at DATETIME NOT NULL, updated_at DATETIME NOT NULL, FOREIGN KEY(vehicle_type_id) REFERENCES vehicle_types(id)); CREATE INDEX idx_promotional_discounts_status ON promotional_discounts(status); CREATE INDEX idx_promotional_discounts_window ON promotional_discounts(starts_at,ends_at);
"#;
const DOWN:&str="DROP TABLE promotional_discounts; DROP TABLE vehicle_type_pricing_cards; DROP TABLE vehicle_types;";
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
