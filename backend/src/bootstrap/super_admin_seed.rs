//! Insert super_admin row when SUPER_ADMIN_EMAIL + SUPER_ADMIN_PASSWORD
//! env vars are set and no super_admin row exists. Idempotent.
//!
//! Uses shared-runtime::hash_password for Argon2id hashing.
//!
//! The row receives permissions_mask = 32767 (SUPER_ADMIN_FULL_MASK per
//! contracts.md §3) and role = "super_admin".

use chrono::Utc;
use sea_orm::{ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};
use system_drive_shared_runtime::hash_password;
use uuid::Uuid;

use crate::models::_entities::users;

pub async fn seed_if_absent(db: &DatabaseConnection) -> anyhow::Result<()> {
    let (Ok(email), Ok(password)) = (
        std::env::var("SUPER_ADMIN_EMAIL"),
        std::env::var("SUPER_ADMIN_PASSWORD"),
    ) else {
        tracing::warn!("super_admin seed skipped because credentials are not configured");
        return Ok(());
    };

    let existing = users::Entity::find()
        .filter(users::Column::Role.eq("super_admin"))
        .one(db)
        .await?;

    if existing.is_some() {
        tracing::info!("super_admin already seeded, skipping");
        return Ok(());
    }

    let phc = hash_password(&password)?;
    let now = Utc::now().naive_utc();

    let am = users::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        role: Set("super_admin".into()),
        permissions_mask: Set(32767),
        gender: Set("male".into()),
        full_name: Set("Super Admin".into()),
        email: Set(email),
        phone: Set("+218000000000".into()),
        phone_network: Set("Madar".into()),
        password_hash: Set(phc),
        token_version: Set(0),
        status: Set("active".into()),
        created_at: Set(now),
        updated_at: Set(now),
    };

    am.insert(db).await?;
    tracing::warn!("super_admin seeded — change the default password immediately");
    Ok(())
}
