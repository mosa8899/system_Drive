//! Phase-one integration checks for cryptographic primitives and schema registration.
use sea_orm::{ConnectionTrait, Database, DatabaseBackend, Statement};
use sea_orm_migration::{MigratorTrait, SchemaManager};
use system_drive_migration::Migrator;
use system_drive_shared_runtime::{
    hash_password, issue_access_token, issue_refresh_token, verify_access_token, verify_password,
    verify_refresh_token, JwtConfig,
};

#[test]
fn password_hash_and_verify_roundtrip() {
    let plain = "StrongPassword#1";
    let phc = hash_password(plain).expect("hash should succeed");
    assert!(verify_password(plain, &phc).expect("verify should succeed"));
    assert!(!verify_password("wrong", &phc).expect("verify wrong should return false"));
}

#[test]
fn access_token_roundtrip() {
    let cfg = JwtConfig::default();
    let secret = "test-secret-32chars-minimum-please";
    let token = issue_access_token(secret, "usr_01", "customer", "female", 0, &cfg).unwrap();
    let claims = verify_access_token(secret, &token).unwrap();
    assert_eq!(claims.sub, "usr_01");
    assert_eq!(claims.role, "customer");
    assert_eq!(claims.gender, "female");
    assert_eq!(claims.token_version, 0);
}

#[test]
fn refresh_token_roundtrip() {
    let cfg = JwtConfig::default();
    let secret = "test-secret-32chars-minimum-please";
    let token = issue_refresh_token(secret, "usr_02", "driver", "male", 3, &cfg).unwrap();
    let claims = verify_refresh_token(secret, &token).unwrap();
    assert_eq!(claims.sub, "usr_02");
    assert_eq!(claims.token_version, 3);
}

#[test]
fn access_token_rejected_as_refresh() {
    let cfg = JwtConfig::default();
    let secret = "test-secret-32chars-minimum-please";
    let access = issue_access_token(secret, "usr_03", "admin", "male", 0, &cfg).unwrap();
    assert!(verify_refresh_token(secret, &access).is_err());
}

#[tokio::test]
async fn phase_two_migrations_create_contract_schema_and_constraints() {
    let database = Database::connect("sqlite::memory:").await.unwrap();
    let manager = SchemaManager::new(&database);
    for migration in Migrator::migrations() {
        let name = migration.name().to_string();
        migration
            .up(&manager)
            .await
            .unwrap_or_else(|error| panic!("migration {name} failed: {error}"));
    }
    let result = database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'password_reset_tokens'",
        ))
        .await
        .unwrap();
    assert!(result.is_some());

    for table in [
        "drivers",
        "vehicle_types",
        "trips",
        "dispatch_offers",
        "trip_messages",
        "payments",
        "subscription_plans",
        "support_tickets",
        "file_objects",
        "background_jobs",
        "monitor_alerts",
    ] {
        let row = database
            .query_one(Statement::from_string(
                DatabaseBackend::Sqlite,
                format!("SELECT name FROM sqlite_master WHERE type = 'table' AND name = '{table}'"),
            ))
            .await
            .unwrap();
        assert!(row.is_some(), "missing contract table {table}");
    }

    let duplicate_email = database.execute(Statement::from_string(
        DatabaseBackend::Sqlite,
        "INSERT INTO users (id, role, permissions_mask, gender, full_name, email, phone, phone_network, password_hash, token_version, status, created_at, updated_at) VALUES ('u1','customer',0,'female','','same@example.com','1','','hash',0,'active','2026-01-01','2026-01-01'), ('u2','customer',0,'female','','same@example.com','2','','hash',0,'active','2026-01-01','2026-01-01')".to_owned(),
    )).await;
    assert!(duplicate_email.is_err());

    let invalid_rating = database.execute(Statement::from_string(
        DatabaseBackend::Sqlite,
        "INSERT INTO trip_ratings (id, trip_id, customer_id, driver_id, rating_value, created_at, updated_at) VALUES ('r1','missing','u1','d1',6,'2026-01-01','2026-01-01')".to_owned(),
    )).await;
    assert!(invalid_rating.is_err());
}
