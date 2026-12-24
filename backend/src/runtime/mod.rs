//! Durable-state-backed RAM projections required by contracts.md §11.

/// Serializes read-modify-write SQLite transactions in the single-writer
/// deployment model. SQLite deferred transactions that read before another
/// writer commits can fail on the first write (or observe a stale snapshot);
/// taking this lock before opening a write transaction keeps concurrent HTTP
/// retries idempotent and single-effect.
pub(crate) static SQLITE_WRITE_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

mod dispatch_timeout_and_continuation_worker;
mod durable_runtime_rebuilder;
mod h3_queue_projection;
mod runtime_projection_models;
mod runtime_state;

#[cfg(test)]
mod runtime_rebuild_contract_tests;

pub(crate) use dispatch_timeout_and_continuation_worker::spawn as spawn_dispatch_worker;
pub(crate) use durable_runtime_rebuilder::RuntimeStateInitializer;
pub(crate) use runtime_projection_models::RuntimeSnapshot;
pub(crate) use runtime_state::RuntimeState;
