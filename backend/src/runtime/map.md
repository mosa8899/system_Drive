# map.md — backend/src/runtime

## Overview

The runtime layer rebuilds RAM projections from durable SQLite state and runs
small continuation workers for server-authoritative timeouts. It never owns
business rules; it invokes domain policies and publishes only committed event
descriptors.

## Module Architecture Pattern

Durable-rebuilder plus bounded polling workers. Initializers rebuild state before
the service becomes ready, while workers poll using server time and remain
recoverable after transient database errors.

## Exposed APIs & Hooks

RuntimeStateInitializer::before_run rebuilds projections and starts the
continuation worker. spawn_dispatch_worker starts dispatch and payment
handshake timeout polling. RuntimeState exposes readiness and projection
replacement for internal runtime consumers.

## Internal Dependencies

Runtime imports domain policies, SeaORM entities, AppContext, and the
process-wide WebSocket event hub. Controllers and frontend modules never import
runtime internals.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| durable_runtime_rebuilder.rs | rebuild RAM projections and expire durable records before readiness |
| dispatch_timeout_and_continuation_worker.rs | poll dispatch offers, stale matching trips, and payment handshake timeouts |
| h3_queue_projection.rs | in-memory H3 queue projection |
| runtime_projection_models.rs | serializable runtime snapshot structures |
| runtime_state.rs | process-local readiness and snapshot state |
| runtime_rebuild_contract_tests.rs | durable rebuild contract tests |
| mod.rs | runtime module registration and internal re-exports |
| map.md | runtime registry and ownership rules |

## Rules

- Workers use server time only and publish after domain transactions commit.
- A worker error is logged and retried on the next poll; it must not crash the
  process or mutate RAM as if a transaction succeeded.
- Runtime state is disposable; SQLite remains the source of truth.
