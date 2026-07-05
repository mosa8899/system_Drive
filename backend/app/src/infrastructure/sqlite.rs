use sea_orm::DatabaseConnection;

use ride_backend_runtime::sqlite::apply_sqlite_pragmas;

pub async fn apply_runtime_sqlite_pragmas(db: &DatabaseConnection) -> Result<(), ride_backend_runtime::sqlite::SqliteBootstrapError> {
    apply_sqlite_pragmas(db).await
}

