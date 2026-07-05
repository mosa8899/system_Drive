use sea_orm::{ConnectionTrait, DatabaseConnection};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SqliteBootstrapError {
    #[error("sqlite pragma execution failed")]
    Sqlite,
}

pub async fn apply_sqlite_pragmas(db: &DatabaseConnection) -> Result<(), SqliteBootstrapError> {
    let pragmas = [
        "PRAGMA foreign_keys = ON;",
        "PRAGMA journal_mode = WAL;",
        "PRAGMA synchronous = NORMAL;",
        "PRAGMA mmap_size = 134217728;",
        "PRAGMA journal_size_limit = 67108864;",
        "PRAGMA cache_size = 2000;",
        "PRAGMA busy_timeout = 5000;",
    ];

    for pragma in pragmas {
        db.execute_unprepared(pragma)
            .await
            .map_err(|_| SqliteBootstrapError::Sqlite)?;
    }

    Ok(())
}

