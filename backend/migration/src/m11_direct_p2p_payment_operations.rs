//! Phase 13 schema: append-only Direct P2P visibility and violation evidence.
//! The tables contain audit metadata only; they never represent platform-held
//! money or mutate a completed financial record.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

const UP: &str = r#"
CREATE TABLE direct_p2p_visibility_audit (
    id TEXT PRIMARY KEY NOT NULL,
    trip_id TEXT NOT NULL,
    viewer_user_id TEXT NOT NULL,
    viewer_role TEXT NOT NULL,
    visible_fields_json TEXT NOT NULL,
    accessed_at DATETIME NOT NULL,
    FOREIGN KEY(trip_id) REFERENCES trips(id),
    FOREIGN KEY(viewer_user_id) REFERENCES users(id)
);
CREATE INDEX idx_direct_p2p_visibility_trip_accessed
    ON direct_p2p_visibility_audit(trip_id, accessed_at);

CREATE TABLE direct_p2p_violation_points (
    id TEXT PRIMARY KEY NOT NULL,
    user_id TEXT NOT NULL,
    trip_id TEXT,
    points INTEGER NOT NULL CHECK(points > 0),
    reason_code TEXT NOT NULL,
    admin_id TEXT NOT NULL,
    created_at DATETIME NOT NULL,
    FOREIGN KEY(user_id) REFERENCES users(id),
    FOREIGN KEY(trip_id) REFERENCES trips(id),
    FOREIGN KEY(admin_id) REFERENCES users(id)
);
CREATE INDEX idx_direct_p2p_violation_user
    ON direct_p2p_violation_points(user_id);
CREATE INDEX idx_direct_p2p_violation_trip
    ON direct_p2p_violation_points(trip_id);
"#;

const DOWN: &str =
    "DROP TABLE direct_p2p_violation_points; DROP TABLE direct_p2p_visibility_audit;";

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager.get_connection().execute_unprepared(UP).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager.get_connection().execute_unprepared(DOWN).await?;
        Ok(())
    }
}
