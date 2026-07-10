use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

const UP: &str = r#"
CREATE UNIQUE INDEX uq_users_email ON users(email);
CREATE UNIQUE INDEX uq_users_phone ON users(phone);
CREATE UNIQUE INDEX uq_break_policies_active_kind ON break_policies(break_kind) WHERE status = 'active';
CREATE TABLE drivers (id TEXT PRIMARY KEY NOT NULL, user_id TEXT NOT NULL UNIQUE, gender TEXT NOT NULL, birth_date DATE NOT NULL, secondary_phone TEXT NOT NULL, secondary_phone_network TEXT NOT NULL, vehicle_type_id TEXT NOT NULL, vehicle_plate_number TEXT NOT NULL, vehicle_brand TEXT NOT NULL, vehicle_model TEXT NOT NULL, vehicle_color TEXT NOT NULL, driver_state TEXT NOT NULL DEFAULT 'offline', kyc_state TEXT NOT NULL DEFAULT 'documents_pending', is_suspended BOOLEAN NOT NULL DEFAULT 0, final_approved_at DATETIME, current_subscription_id TEXT, active_h3_cell_8 TEXT, queue_joined_at DATETIME, last_cell_changed_at DATETIME, last_assigned_at DATETIME, break_state TEXT NOT NULL DEFAULT 'none', break_kind TEXT, heartbeat_at DATETIME, created_at DATETIME NOT NULL, updated_at DATETIME NOT NULL, FOREIGN KEY(user_id) REFERENCES users(id));
CREATE INDEX idx_drivers_classification ON drivers(active_h3_cell_8, gender, vehicle_type_id); CREATE INDEX idx_drivers_kyc_state ON drivers(kyc_state);
CREATE TABLE driver_documents (id TEXT PRIMARY KEY NOT NULL, driver_id TEXT NOT NULL, document_type TEXT NOT NULL, file_ref TEXT NOT NULL, status TEXT NOT NULL, issued_at DATETIME, expires_at DATETIME, reviewer_id TEXT, reviewed_at DATETIME, rejection_reason TEXT, created_at DATETIME NOT NULL, updated_at DATETIME NOT NULL, UNIQUE(driver_id, document_type), FOREIGN KEY(driver_id) REFERENCES drivers(id)); CREATE INDEX idx_driver_documents_status ON driver_documents(status);
CREATE TABLE driver_background_checks (id TEXT PRIMARY KEY NOT NULL, driver_id TEXT NOT NULL UNIQUE, provider_name TEXT NOT NULL, provider_ref TEXT NOT NULL, result TEXT NOT NULL, checked_at DATETIME NOT NULL, reviewer_id TEXT, notes TEXT NOT NULL DEFAULT '', created_at DATETIME NOT NULL, FOREIGN KEY(driver_id) REFERENCES drivers(id)); CREATE INDEX idx_driver_background_checks_result ON driver_background_checks(result);
CREATE TABLE driver_vehicle_history (id TEXT PRIMARY KEY NOT NULL, driver_id TEXT NOT NULL, old_vehicle_type_id TEXT NOT NULL, new_vehicle_type_id TEXT NOT NULL, admin_id TEXT, reason TEXT NOT NULL, effective_at DATETIME NOT NULL, created_at DATETIME NOT NULL, FOREIGN KEY(driver_id) REFERENCES drivers(id)); CREATE INDEX idx_driver_vehicle_history_driver_effective ON driver_vehicle_history(driver_id, effective_at);
CREATE TABLE driver_vehicle_change_requests (id TEXT PRIMARY KEY NOT NULL, driver_id TEXT NOT NULL, requested_vehicle_type_id TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'pending', reason TEXT NOT NULL, review_notes TEXT, reviewed_by_admin_id TEXT, created_at DATETIME NOT NULL, updated_at DATETIME NOT NULL, FOREIGN KEY(driver_id) REFERENCES drivers(id)); CREATE INDEX idx_driver_vehicle_change_requests_status ON driver_vehicle_change_requests(status);
"#;
const DOWN: &str = r#"DROP TABLE driver_vehicle_change_requests; DROP TABLE driver_vehicle_history; DROP TABLE driver_background_checks; DROP TABLE driver_documents; DROP TABLE drivers; DROP INDEX uq_break_policies_active_kind; DROP INDEX uq_users_phone; DROP INDEX uq_users_email;"#;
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
