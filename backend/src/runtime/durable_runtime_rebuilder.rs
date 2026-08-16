use std::collections::HashMap;

use anyhow::Context;
use async_trait::async_trait;
use chrono::Utc;
use loco_rs::app::{AppContext, Initializer};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set,
    TransactionTrait,
};

use crate::{
    domain::driver_dispatch_eligibility_policy::{
        is_queue_eligible, parse_server_time, subscription_is_eligible,
    },
    models::_entities::{
        break_policies, dispatch_offers, dispute_tickets, driver_queue_markers,
        driver_subscription_exemptions, driver_subscriptions, drivers, panic_incidents, payments,
        support_tickets, system_settings, trip_conversations, trip_messages, trips, users,
    },
    runtime::spawn_dispatch_worker,
};

use super::{
    h3_queue_projection::queue_projection,
    runtime_projection_models::{RuntimeDriverProjection, RuntimeSnapshot},
    RuntimeState,
};

const DEFAULT_HEARTBEAT_RECOVERY_GRACE_SECONDS: i64 = 60;

pub(crate) struct RuntimeStateInitializer;

#[async_trait]
impl Initializer for RuntimeStateInitializer {
    fn name(&self) -> String {
        "durable-runtime-state".into()
    }

    async fn before_run(&self, ctx: &AppContext) -> loco_rs::Result<()> {
        let state = RuntimeState::new();
        ctx.shared_store.insert(state.clone());
        RuntimeRebuilder::new(&ctx.db)
            .rebuild(&state)
            .await
            .map_err(|error| loco_rs::Error::Message(format!("runtime rebuild: {error:#}")))?;
        spawn_dispatch_worker(ctx.clone());
        Ok(())
    }
}

pub(crate) struct RuntimeRebuilder<'a> {
    db: &'a DatabaseConnection,
}

impl<'a> RuntimeRebuilder<'a> {
    pub(crate) fn new(db: &'a DatabaseConnection) -> Self {
        Self { db }
    }

    pub(crate) async fn rebuild(&self, state: &RuntimeState) -> anyhow::Result<()> {
        self.expire_elapsed_dispatch_offers().await?;
        let snapshot = self.load_snapshot().await?;
        state.replace_after_rebuild(snapshot).await;
        tracing::info!("runtime projections rebuilt from durable state");
        Ok(())
    }

    async fn expire_elapsed_dispatch_offers(&self) -> anyhow::Result<()> {
        let now = Utc::now().naive_utc();
        let pending_offers = dispatch_offers::Entity::find()
            .filter(dispatch_offers::Column::Status.eq("pending"))
            .all(self.db)
            .await
            .context("load pending dispatch offers")?;
        let elapsed: Vec<_> = pending_offers
            .into_iter()
            .filter(|offer| {
                parse_server_time(&offer.expires_at).is_some_and(|expires_at| expires_at <= now)
            })
            .collect();

        if elapsed.is_empty() {
            return Ok(());
        }

        let transaction = self
            .db
            .begin()
            .await
            .context("begin offer-expiry transaction")?;
        for offer in elapsed {
            let mut expired_offer: dispatch_offers::ActiveModel = offer.clone().into();
            expired_offer.status = Set("expired".into());
            expired_offer.timeout_at = Set(Some(now.to_string()));
            expired_offer
                .update(&transaction)
                .await
                .with_context(|| format!("expire dispatch offer {}", offer.id))?;

            if let Some(driver) = drivers::Entity::find_by_id(&offer.driver_id)
                .one(&transaction)
                .await
                .with_context(|| format!("load driver {} for expired offer", offer.driver_id))?
            {
                if driver.driver_state == "dispatch_pending" {
                    let mut idle_driver: drivers::ActiveModel = driver.into();
                    idle_driver.driver_state = Set("online_idle".into());
                    idle_driver.updated_at = Set(now.to_string());
                    idle_driver.update(&transaction).await.with_context(|| {
                        format!("restore driver {} after expired offer", offer.driver_id)
                    })?;
                }
            }
        }
        transaction
            .commit()
            .await
            .context("commit offer-expiry transaction")?;
        Ok(())
    }

    async fn load_snapshot(&self) -> anyhow::Result<RuntimeSnapshot> {
        let now = Utc::now().naive_utc();
        let settings = system_settings::Entity::find().all(self.db).await?;
        let settings_by_key: HashMap<_, _> = settings
            .into_iter()
            .map(|setting| (setting.key, setting.value_json))
            .collect();
        let heartbeat_grace_seconds = settings_by_key
            .get("heartbeat_recovery_grace_seconds")
            .and_then(|value| serde_json::from_str::<i64>(value).ok())
            .filter(|value| *value >= 0)
            .unwrap_or(DEFAULT_HEARTBEAT_RECOVERY_GRACE_SECONDS);

        let all_drivers = drivers::Entity::find().all(self.db).await?;
        let users_by_id: HashMap<_, _> = users::Entity::find()
            .all(self.db)
            .await?
            .into_iter()
            .map(|user| (user.id.clone(), user))
            .collect();
        let subscriptions = driver_subscriptions::Entity::find().all(self.db).await?;
        let exemptions = driver_subscription_exemptions::Entity::find()
            .all(self.db)
            .await?;
        let queue_markers = driver_queue_markers::Entity::find().all(self.db).await?;

        let mut active_drivers = HashMap::new();
        let mut h3_queues = std::collections::BTreeMap::new();
        for driver in &all_drivers {
            let subscription_eligible =
                subscription_is_eligible(driver, &subscriptions, &exemptions, now);
            active_drivers.insert(
                driver.id.clone(),
                RuntimeDriverProjection {
                    id: driver.id.clone(),
                    user_id: driver.user_id.clone(),
                    driver_state: driver.driver_state.clone(),
                    kyc_state: driver.kyc_state.clone(),
                    subscription_eligible,
                    active_h3_cell_8: driver.active_h3_cell_8.clone(),
                    heartbeat_at: driver.heartbeat_at.clone(),
                },
            );
            if is_queue_eligible(
                driver,
                users_by_id.get(&driver.user_id),
                subscription_eligible,
                now,
                heartbeat_grace_seconds,
            ) {
                if let Some((key, entry)) = queue_projection(driver, &queue_markers) {
                    h3_queues.entry(key).or_insert_with(Vec::new).push(entry);
                }
            }
        }
        for queue in h3_queues.values_mut() {
            queue.sort();
        }

        let open_trips = trips::Entity::find()
            .filter(trips::Column::TripState.is_in([
                "requested",
                "matching",
                "driver_assigned",
                "arrived",
                "in_progress",
            ]))
            .all(self.db)
            .await?
            .into_iter()
            .map(|trip| (trip.id.clone(), trip))
            .collect();
        let dispatch_offers = dispatch_offers::Entity::find()
            .filter(dispatch_offers::Column::Status.eq("pending"))
            .all(self.db)
            .await?
            .into_iter()
            .map(|offer| (offer.id.clone(), offer))
            .collect();
        let conversations = trip_conversations::Entity::find()
            .filter(trip_conversations::Column::State.ne("expired"))
            .all(self.db)
            .await?
            .into_iter()
            .map(|conversation| (conversation.id.clone(), conversation))
            .collect();
        let mut conversation_messages: HashMap<String, Vec<trip_messages::Model>> = HashMap::new();
        for message in trip_messages::Entity::find().all(self.db).await? {
            conversation_messages
                .entry(message.conversation_id.clone())
                .or_default()
                .push(message);
        }
        for messages in conversation_messages.values_mut() {
            messages.sort_by_key(|message| message.sequence_number);
        }

        Ok(RuntimeSnapshot {
            settings: settings_by_key,
            break_policies: break_policies::Entity::find()
                .filter(break_policies::Column::Status.eq("active"))
                .all(self.db)
                .await?,
            active_drivers,
            open_trips,
            dispatch_offers,
            h3_queues,
            conversations,
            conversation_messages,
            payments: payments::Entity::find()
                .all(self.db)
                .await?
                .into_iter()
                .map(|payment| (payment.id.clone(), payment))
                .collect(),
            disputes: dispute_tickets::Entity::find()
                .filter(dispute_tickets::Column::Status.is_in(["open", "assigned"]))
                .all(self.db)
                .await?
                .into_iter()
                .map(|ticket| (ticket.id.clone(), ticket))
                .collect(),
            active_panic_incidents: panic_incidents::Entity::find()
                .filter(panic_incidents::Column::State.is_in(["active", "acknowledged"]))
                .all(self.db)
                .await?
                .into_iter()
                .map(|incident| (incident.id.clone(), incident))
                .collect(),
            open_support_tickets: support_tickets::Entity::find()
                .filter(support_tickets::Column::State.is_in([
                    "open",
                    "assigned",
                    "waiting_customer",
                    "reopened",
                ]))
                .all(self.db)
                .await?
                .into_iter()
                .map(|ticket| (ticket.id.clone(), ticket))
                .collect(),
        })
    }
}
