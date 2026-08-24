# AGENTS.md - Project Configuration

## Tech Stack
- **Backend**: Rust + Loco.rs 0.16.4 + SeaORM 1.1 + SQLite (WAL mode)
- **Frontend**: React 18 + TypeScript + Vite + Tauri 2.x
- **Auth**: JWT + Argon2id passwords
- **Shared**: TypeScript contracts, enums, fixtures, and UI primitives

## Workspace Layout
```
backend/
├── src/
│   ├── bin/main.rs          # Binary entrypoint (Loco CLI)
│   ├── lib.rs                # Library re-exports
│   ├── app.rs                # App struct + Hooks impl
│   ├── bootstrap/            # Initializers: WAL, super_admin seed, break policies
│   ├── features/             # DDD bounded contexts: authentication, trips, driver,
│   │                         #   dispatch, catalog, subscriptions, payments, support,
│   │                         #   notifications, administration
│   │   └── (see features/map.md and each bounded-context map.md)
│   ├── controllers/          # Shared HTTP compatibility facade: routes, errors, health
│   │   └── (see controllers/map.md for the full file registry)
│   ├── domain/               # Shared Rust compatibility facade for stable module names
│   │                         # Policy modules are physically under features/*/domain
│   │   └── (see domain/map.md for the full registry)
│   ├── models/               # SeaORM entities + _entities/
│   ├── runtime/              # RAM projections + durable rebuilder + dispatch continuation worker
│   └── ws/                   # TripEventHub — process-wide WS event broadcast (authorized-only)
├── migration/
│   └── src/m01..m10          # identity/auth, settings+recovery, password reset, KYC,
│                             #   vehicle catalog+pricing, trips+dispatch, conversations+payments,
│                             #   subscriptions+mypay, support+panic+files, notifications+jobs
├── shared-runtime/          # Argon2id, JWT, SHA-256 helpers
└── config/                  # Loco environment configs

shared/                      # TypeScript: enums, errors, permissions, contracts, fixtures
client-app/                  # Tauri 2 + React — application/features/platform structure
driver-app/                  # Tauri 2 + React — application/features/platform structure
admin-dashboard/            # Tauri 2 + React — operational admin console (Phase 15)
docs/                        # contracts.md + architecture.md
```

Each top-level app directory will have its own `Cargo.toml` wrapper in future phases.

## Current Scope (Phases 1–15 — In Progress)
- Phase 13 implemented: Direct P2P payment handshake, disputes, audit, and customer enforcement. Customer/driver answer endpoints enforce participant and state guards, transfer-proof metadata for onepay/local_transfer, transaction-bound idempotency, contradictory-answer conflict_disputed handling, server-time timeout expiry, dispute creation, conversation retention, and post-commit WS events. Admin dispute list/assignment/resolution and Direct P2P payment projections write direct_p2p_visibility_audit; platform commission and collected-money fields remain zero because the platform never holds settlement funds. Customer violation points are append-only, require a disputed trip when attached, use configurable direct_p2p.suspension_threshold (default 3), suspend accounts with token-version/session invalidation, and support audited reactivation/reset. Migration m11, shared DTOs, REST routes, runtime continuation, and the end-to-end contract test tests/trip_tracking_lifecycle_network_integration.rs are included.
- Phases 1–9 implemented: shared contracts/enums/fixtures, migrations m01–m10, Argon2id/JWT runtime, auth + rate limits, health, settings/break policies with masked secrets + audit, trip conversation (REST + websocket, AES-GCM at rest, membership guards), vehicle catalog & pricing with fallback-geodesic estimates, subscription plan catalog (scoped by gender+vehicle_type with immutable price windows), driver profile/KYC lifecycle with document completeness + background-check gating, subscription exemptions + discount grants + driver vehicle change requests with admin review.
- Phase 10 implemented: **subscription day credits** (`admin.grantSubscriptionDayCredits` — MANAGE_DRIVERS 8, dispute-ticket guard → `ERR_DAY_CREDIT_REQUIRES_DISPUTED_TRIP`, atomically extends a live `active`/`grace_period` subscription's `ends_at` from `max(now, ends_at)` with `applied_at`/`applied_subscription_id`, older pending credits are drained FIFO before each new grant; financial + auth audit). `driver.getActiveSubscription` returns the live row (`active`/`grace_period`/`exempted`/`overridden`) or a window-gated derived `exempted` facade; `pending_payment` rows are not surfaced (404). Exemption FSM §8.6 is window-gated and flips only `active`/`grace_period` → `exempted` (admin grants never flip `pending_payment`); revoke restores `pending_payment`. MyPay paid checkout/webhook remains contract-blocked (§14).
- Phase 11 implemented: **trip creation + durable dispatch** (`customer.tripCreate` — stateless re-quote with promo resolution and `client_request_id` dedupe, `ERR_TRIP_ALREADY_ACTIVE` guard; `dispatch.ride_request` over WS). Matching scans pickup-cell rings 0..=3 durably inside the dispatch transaction (seniority = `queue_joined_at ASC, last_assigned_at ASC, id ASC`), filtering `online_idle`/approved/`!suspended`/`break_state=none`/fresh-heartbeat/eligible-subscription drivers and skipping anyone with a prior offer for the trip. Single 30s `pending` offer; accept pins `matching → driver_assigned` (idempotent replay for same driver, else `ERR_DISPATCH_CONFLICT`) and preserves `queue_joined_at` via an `assigned` marker; decline/timeout demote to the back of the queue (`driver_decline`/`driver_timeout` markers) and continue matching; no-driver cancels as `no_driver_available` and broadcasts `trip.cancelled`. Continuation worker (`dispatch_continuation_poll_seconds=5`) expires overdue offers. WS hub (`TripEventHub`) delivers only to authorized recipients; tests: `tests/trip_dispatch_network_integration.rs` (5 end-to-end cases).
- Phase 12 implemented: **trip tracking + lifecycle + driver presence**. Full arrive/start/complete FSM (`driver.markTripArrived`, `driver.startTrip`, `driver.completeTrip` — §8.1) with idempotent replay, assigned-driver guard, `ERR_TRIP_INVALID_STATE`. Completion opens payment handshake (`pending_customer`, §8.5), freezes conversation (§8.4), emits `payment.awaiting_customer_answer` + `trip.conversation_frozen` + `trip.status_changed`. Customer/driver cancellation (`customer.cancelTrip`, WS `trip.cancel` — §8.1) from `matching`/`driver_assigned`/`arrived` only; `in_progress` rejected. Pending offers expired, driver seniority preserved (customer cancel) or stamped fresh (driver cancel), conversation frozen. Driver presence FSM (`driver.updateStatus` PATCH + WS `driver.status` — §8.3): go-online guard (`ERR_DRIVER_NOT_APPROVED`, `ERR_SUBSCRIPTION_EXPIRED`), break start/end with policy validation + queue re-entry, heartbeat refresh (WS `driver.heartbeat`). Location ingest (`driver.publishLocation` + batch + WS `driver.location` — §11): durable `location_snapshots`, authorized `driver.location` + `trip.eta` broadcasts during active trips, H3 cell movement with debounce (45s + 5 consecutive samples), `DriverH3CellMovementTracker` RAM state. Trip reads: `customer.getActiveTrip` (§4.1 `CustomerActiveTripResponseDTO` with post-assignment driver contact), `customer.getTrip`, `customer.listTripHistory`, `driver.getActiveTrip` (§4.1 `DriverActiveTripDTO`), `driver.getTrip`, `driver.listTripHistory`. WS session extended with `driver.location` (30/min bucket), `driver.heartbeat`, `driver.status`, `trip.cancel` inputs. Tests: `tests/trip_tracking_lifecycle_network_integration.rs` (5 end-to-end cases: full lifecycle + payment handshake, cancellation FSM + queue re-entry, location privacy + H3 debounce, presence guards, WS event contract).
- Phase 14 fully implemented (Nov 2026 delta): **file upload via signed intent** (`POST /files/uploads` → `pending` `payment_proof_1y`/`kyc_7y`, `POST /files/{file_ref}/complete` → `clean`, `POST /files/{file_ref}/signed-access` capped 300s with `file_access_audit`; never returns `bucket`/`object_key_ciphertext`), **GPS batch recovery** (driver 3s live `location_snapshots`, 200-sample Zustand buffer ordered FIFO, `POST /driver/location/batch` after reconnect), **trip conversation + outbox** (lazy after `driver_assigned`, `client_message_id` idempotency, Zustand pending queue with reconnect flush, `frozen` → `retained_for_dispute`/`expired`, WS `trip.message_created` invalidates query), **KYC screens** (profile patch, 8-type document upload via file intent, `POST /driver/kyc/submit` gating) and **vehicle-change screens** (`POST /driver/vehicle-change-requests` + admin reset flow), and **Direct P2P proof** in customer payment answer (`external_ref_id` + `proof_image_ref` for `onepay`/`local_transfer` via signed intent). Tests: `tests/file_upload_signed_intent_network_integration.rs` (intent/complete/signed-access, validation, ownership, audit). Offline mutations use `client_request_id` and `driver.publishBatchLocation`.
- `client-app` and `driver-app` are mature Feature-First `application/` / `features/` / `platform/` Tauri apps; `admin-dashboard` now contains the first Phase 15 vertical slice.
- Phase 15 first vertical slice: `admin-dashboard/` provides a Tauri 2 operational console with Stronghold admin sessions, authenticated `/api/v1` REST, monitor/settings invalidation hints, `permissions_mask` session projection, KYC approve/reject and dispute assignment actions, and KYC/dispute/direct-payment/subscription/settings/break-policy overview cards. Analytics/export, support, emergency, H3, and audit-log DTOs remain contract-blocked until their payload shapes and routes are fixed.
- Phase 14 organization is active: backend bounded-context files are under `backend/src/features/{trips,support,notifications,files}` while `controllers/` and `domain/` provide stable `#[path]` compatibility facades.
- All DTOs mirror `shared/src/contracts/` exactly; no field or enum is invented outside `contracts.md`.

## Validation Targets
- `cargo check --manifest-path backend/Cargo.toml`
- `cargo test --manifest-path backend/Cargo.toml`
- `cargo clippy --manifest-path backend/Cargo.toml`
- `npm --prefix shared run build`

## Mandatory Backend Test Policy
- Every backend behavior change must include or update automated tests in the same change; a backend change is not complete until its relevant tests pass.
- Domain rules require unit or database-backed contract tests covering happy path, authorization, invalid state/input, idempotency or concurrency where applicable, and the exact contract error code.
- REST or WebSocket changes require an end-to-end network integration test against an isolated server process, including authentication, wire envelope, rejection behavior, and delivery only to authorized recipients.
- Migration, entity, index, or constraint changes require a clean-SQLite migration test and at least one assertion for every new invariant.
- Security-sensitive changes (JWT, passwords, secrets, encryption, rate limits, file access) require both success and failure-path tests; startup-required secrets must be tested as boot failures when absent or invalid.
- Every bug fix must add a regression test that fails before the fix and passes after it. Tests must use isolated temporary data and must not depend on developer databases, ports, credentials, or network providers.
- Before handoff, run all Validation Targets. Do not claim completion when a relevant test is skipped, flaky, or blocked; state the gap and resolve it before proceeding when possible.

## Conventions
- Keep files focused and under roughly 300 lines when creating new modules.
- Prefer surgical edits over broad refactors unless the current structure is broken.
- Reuse `shared/` for contracts and UI primitives instead of duplicating types.
- Keep frontend routing simple and Tauri-friendly by using `HashRouter` where needed.
- Use secure storage for admin tokens; avoid `localStorage` for auth secrets.
- Require `JWT_SECRET` (32+ chars) and `CHAT_ENCRYPTION_KEY` (base64url encoding of exactly 32 bytes) in every runtime environment; password reset also requires SMTP_HOST, SMTP_USERNAME, SMTP_PASSWORD, SMTP_FROM, and PASSWORD_RESET_URL.
