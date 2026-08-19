# Map — backend/tests

## Overview

The integration-test module verifies the backend's HTTP, WebSocket, persistence,
authorization, and lifecycle contracts against isolated SQLite databases and
real server processes. Tests are grouped by bounded business surface so each
file remains focused while shared boot and wire helpers stay reusable.

## Module Architecture Pattern

Network contract tests with a shared isolated-server fixture and small domain
scenario modules. Test modules must assert wire envelopes, authorization,
durable state, event delivery, invalid input, idempotency, and concurrency when
the exercised policy can be called concurrently.

## Exposed APIs & Hooks

The test support module exposes the isolated `TestServer` fixture, authentication
token helpers, HTTP/WebSocket request helpers, seed data helpers, polling
helpers, and database assertion helpers. Scenario modules call these helpers
only; production controllers and domain policies remain the system under test.

## Internal Dependencies

Tests depend on the backend crate, migration crate, SeaORM, Reqwest, Tokio,
Tokio Tungstenite, temporary directories, and the shared wire contracts. Tests
must use temporary SQLite databases, random localhost ports, and test-only
credentials; they must not use developer databases or external providers.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `map.md` | Registry and rules for the backend integration-test module. |
| `shared_runtime_roundtrips.rs` | Shared runtime cryptography, JWT, and migration invariants. |
| `trip_conversation_network_integration.rs` | Conversation, catalog, KYC, subscription, and vehicle-change network contracts. |
| `trip_dispatch_network_integration.rs` | Trip creation, durable dispatch, offer FSM, timeout, and dispatch recovery contracts. |
| `trip_tracking_lifecycle_network_integration.rs` | Trip tracking, lifecycle, presence, location, and WebSocket scenario coverage. |
| `trip_tracking_lifecycle_network_support.rs` | Reusable isolated-server, authentication, wire, polling, and SQL helpers for tracking scenarios. |
| `trip_tracking_lifecycle_concurrency_network_integration.rs` | Regression coverage for concurrent lifecycle/cancellation requests and exactly-once state transition effects. |

## Rules

- Keep newly created test files near the repository's ~300-line ceiling; split
  scenario groups and support helpers when a file grows beyond it.
- Every backend behavior change adds a happy-path, authorization, rejection,
  idempotency, or concurrency assertion appropriate to the behavior.
- Tests must persist state before asserting broadcasts and must verify that
  unauthorized WebSocket recipients receive no private event.
