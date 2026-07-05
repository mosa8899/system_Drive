use chrono::Utc;
use sea_orm::{ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, Set};
use sea_orm_migration::prelude::*;
use uuid::Uuid;

use ride_backend_entity::users;
use ride_backend_runtime::{
    bootstrap::SuperAdminSeedProfile,
    security::password::hash_password,
};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        ensure_seeded(db).await.map_err(|err| DbErr::Custom(err.to_string()))
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        Ok(())
    }
}

async fn ensure_seeded(db: &impl ConnectionTrait) -> Result<(), SeedError> {
    let seed = SuperAdminSeedProfile::from_env();
    let existing = users::Entity::find()
        .filter(users::Column::Email.eq(seed.email.to_lowercase()))
        .one(db)
        .await
        .map_err(SeedError::Db)?;

    if existing.is_some() {
        return Ok(());
    }

    let password_hash = hash_password(&seed.password)?;
    let now = Utc::now();

    let active_model = users::ActiveModel {
        id: Set(Uuid::new_v4()),
        email: Set(seed.email.to_lowercase()),
        phone: Set(None),
        full_name: Set(Some(seed.full_name)),
        password_hash: Set(password_hash),
        role: Set(seed.role),
        gender: Set(seed.gender),
        token_version: Set(0),
        is_active: Set(true),
        created_at: Set(now),
        updated_at: Set(now),
    };

    active_model.insert(db).await.map_err(SeedError::Db)?;
    Ok(())
}

#[derive(Debug, thiserror::Error)]
enum SeedError {
    #[error("database error")]
    Db(#[from] sea_orm::DbErr),
    #[error("password hashing error")]
    Password(#[from] ride_backend_runtime::security::password::PasswordError),
}
