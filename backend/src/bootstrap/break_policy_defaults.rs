//! Default break policy rows — one per BreakKind enum variant.
//! Inserted idempotently on boot. When admin creates custom policies these
//! defaults act as the floor configuration.

use chrono::Utc;
use sea_orm::{ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};
use uuid::Uuid;

use crate::models::_entities::break_policies;

pub async fn insert_defaults(db: &DatabaseConnection) -> anyhow::Result<()> {
    let kinds: &[(&str, i32, i32, i32)] = &[
        ("prayer", 10, 15, 10),
        ("fuel", 15, 30, 5),
        ("lunch", 30, 60, 2),
        ("personal", 5, 15, 5),
    ];

    let now = Utc::now().naive_utc();

    for (kind, default_min, max_min, max_daily) in kinds {
        let existing = break_policies::Entity::find()
            .filter(break_policies::Column::BreakKind.eq(*kind))
            .one(db)
            .await?;

        if existing.is_some() {
            continue;
        }

        let am = break_policies::ActiveModel {
            id: Set(Uuid::new_v4().to_string()),
            break_kind: Set(kind.to_string()),
            default_duration_minutes: Set(*default_min),
            max_duration_minutes: Set(*max_min),
            max_daily_count: Set(*max_daily),
            status: Set("active".into()),
            reason: Set("system_default".into()),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        };
        am.insert(db).await?;
    }

    tracing::info!("default break policies seeded");
    Ok(())
}
