# Map — backend/tests

## Overview

The integration-test module verifies the backend's HTTP, WebSocket, persistence,
authorization, and lifecycle contracts against isolated SQLite databases and
real server processes. Tests are grouped by bounded business surface, with the
tracking file currently containing its scenario and fixture helpers together.

## Module Architecture Pattern

Network contract tests with isolated-server fixtures and bounded domain
scenario sections. Test modules must assert wire envelopes, authorization,
durable state, event delivery, invalid input, idempotency, and concurrency when
the exercised policy can be called concurrently.

## Exposed APIs & Hooks

The tracking integration test exposes an isolated `TestServer` fixture,
authentication token helpers, HTTP/WebSocket request helpers, seed data helpers,
polling helpers, and database assertion helpers. These helpers exercise the
production controllers and domain policies without replacing them.

## Internal Dependencies

Tests depend on the backend crate, migration crate, SeaORM, Reqwest, Tokio,
Tokio Tungstenite, temporary directories, and the shared wire contracts. Tests
must use temporary SQLite databases, random localhost ports, and test-only
credentials; they must not use developer databases or external providers.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `map.md` | Registry and rules for the backend integration-test module. |
| `admin_dashboard_cors_network_integration.rs` | Isolated HTTP CORS preflight and dashboard-origin regression contract. |
| `shared_runtime_roundtrips.rs` | Shared runtime cryptography, JWT, and migration invariants. |
| `trip_conversation_network_integration.rs` | Conversation, catalog, KYC, subscription, and vehicle-change network contracts. |
| `trip_dispatch_network_integration.rs` | Trip creation, durable dispatch, offer FSM, timeout, and dispatch recovery contracts. |
| `trip_tracking_lifecycle_network_integration.rs` | Trip tracking, lifecycle, presence, location, payment handshake/dispute/timeout, WebSocket, and concurrent-retry scenarios plus their isolated-server helpers. |

## Rules

- Keep newly created test files near the repository's ~300-line ceiling; the
  current tracking file is a follow-up modularization item because its existing
  fixture and scenario content is substantially larger.
- Every backend behavior change adds a happy-path, authorization, rejection,
  idempotency, or concurrency assertion appropriate to the behavior.
- Tests must persist state before asserting broadcasts and must verify that
  unauthorized WebSocket recipients receive no private event.
