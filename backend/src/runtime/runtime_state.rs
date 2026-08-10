use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use tokio::sync::RwLock;

use super::RuntimeSnapshot;

/// Process-local projections. SQLite remains the source of truth.
#[derive(Clone, Debug)]
pub(crate) struct RuntimeState {
    snapshot: Arc<RwLock<RuntimeSnapshot>>,
    ready: Arc<AtomicBool>,
}

impl RuntimeState {
    pub(crate) fn new() -> Self {
        Self {
            snapshot: Arc::new(RwLock::new(RuntimeSnapshot::default())),
            ready: Arc::new(AtomicBool::new(false)),
        }
    }

    pub(crate) fn is_ready(&self) -> bool {
        self.ready.load(Ordering::Acquire)
    }

    #[allow(dead_code)] // Read API is consumed by trip, dispatch, and websocket phases.
    pub(crate) async fn snapshot(&self) -> RuntimeSnapshot {
        self.snapshot.read().await.clone()
    }

    pub(crate) async fn replace_after_rebuild(&self, snapshot: RuntimeSnapshot) {
        *self.snapshot.write().await = snapshot;
        self.ready.store(true, Ordering::Release);
    }

    pub(crate) async fn replace_settings_and_break_policies(
        &self,
        settings: std::collections::HashMap<String, String>,
        break_policies: Vec<crate::models::_entities::break_policies::Model>,
    ) {
        let mut snapshot = self.snapshot.write().await;
        snapshot.settings = settings;
        snapshot.break_policies = break_policies;
    }
}
