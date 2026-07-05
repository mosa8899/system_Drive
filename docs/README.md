# Backlog Index

This folder is the planning source of truth for the platform.

Recommended build order:

1. `shared-contracts-backlog.md`
2. `backend-services-backlog.md`
3. `client-app-backlog.md`
4. `driver-app-backlog.md`
5. `admin-dashboard-backlog.md`
6. `ops-and-local-backlog.md`

File roles:

- `shared-contracts-backlog.md` defines canonical DTOs, enums, events, and validation rules.
- `backend-services-backlog.md` defines the Loco.rs, SeaORM, SQLite, auth, settings, and worker layers.
- `client-app-backlog.md` defines the customer-facing Tauri + React surface.
- `driver-app-backlog.md` defines the driver-facing Tauri + React surface.
- `admin-dashboard-backlog.md` defines the admin and monitoring surface.
- `ops-and-local-backlog.md` defines deployment, MyPay, SMTP, support tickets, panic handling, and promotional discounts.

Integrated planning status:

- The backlog files now contain embedded planning blueprints rather than separate side documents.
- Shared contracts include canonical enum wire values, DTO registry, REST operation registry, WebSocket event registry, initial FSM tables, error catalog, traceability, and MVP cut.
- Backend planning includes workspace/module boundaries, migration order, table blueprint, SQLite WAL discipline, transaction map, route ownership, and worker ownership.
- Customer, driver, and dashboard planning includes route maps, reducer/state expectations, recovery rules, permission workflows, safety constraints, and forbidden surfaces.
- Operations planning includes environment matrix, startup health checks, backup/restore contract, provider assumption register, incident runbooks, CI gates, Direct P2P Settlement Console production gates, and the planning-to-implementation exit gate.
- Libya local operating rules are now part of the planning baseline: customer minimal registration, full driver profile and KYC approval before subscription checkout, same-gender H3 matching, 30-second fare-hidden driver dispatch, generated male/female vehicle pricing cards, two-step direct payment confirmation, 0% trip commission, no platform financial intermediary, direct rider-driver settlement by cash, bank/local transfer, or OnePay/direct transfer, customer abuse restrictions, priority rematch after driver cancellation, and manual driver subscription compensation.
- Direct P2P Settlement Console is a production-only admin surface for real trip records. It exposes driver receiving credentials to the rider only after acceptance, gates rider information shared to the driver behind explicit per-trip consent, forbids national ID/KYC document exposure to drivers, and excludes simulation/demo/seed/fake controls plus wallet, payout, refund, withdrawal, or platform-transfer actions.

No implementation code should be generated from a backlog task until its linked blueprint entries are complete enough to avoid inventing request fields, enum values, state transitions, database columns, permissions, provider behavior, or hidden operational assumptions.

Planning rules:

- Wallet flows are intentionally absent.
- MyPay replaces Stripe/PayPal for subscription checkout.
- OnePay is documented only as a direct rider-driver transfer option, not as a platform payment provider or custody path.
- Direct P2P Settlement Console records confirmation, dispute, violation, restriction, and subscription-compensation decisions; it never creates or mediates movement of trip fare money.
- Support, panic, and promotion work should be tracked through the sixth backlog so the core app backlogs stay focused on app surfaces.

Planning completion gate:

- The project must not move from planning to implementation until the shared contracts define the canonical OpenAPI surface, WebSocket discriminated unions, enum wire values, error catalog, and state-machine transition tables.
- The backend plan must include a migration-ready ERD, table ownership map, transaction boundaries for every money/trip/dispatch mutation, and SQLite WAL concurrency rules.
- The customer, driver, and admin plans must include route maps, screen-state maps, offline/reconnect behavior, permission visibility rules, and contract fixtures for every screen that calls an API or consumes a WebSocket event.
- The operations plan must include local, staging, and production environment contracts, backup/restore proof, secret handling, MyPay/SMTP integration boundaries, and release gates.
- The Direct P2P Settlement Console must have contract, UI, backend, admin, and operational tests proving visibility timing, rider consent, forbidden identity fields, forbidden simulation controls, forbidden money-movement controls, dispute creation, audit history, violation points, and subscription-only compensation.
- A task is implementation-ready only when its acceptance criteria can be tested from shared contracts without inventing request fields, enum values, status transitions, or hidden infrastructure assumptions.

Implementation readiness order:

1. Freeze canonical enum values, DTO names, REST schemas, WebSocket schemas, and error codes.
2. Freeze the database ERD, reversible migration order, indexes, CHECK constraints, and audit-retention rules.
3. Freeze state machines for trip lifecycle, dispatch, direct payment confirmation, driver availability, KYC, subscription, support, panic incidents, and disputes.
4. Freeze app route maps and dashboard permission matrix against the shared contracts.
5. Freeze local development, CI, backup, deployment, and provider-integration runbooks.
6. Only after the previous gates pass, generate backend migrations, API handlers, frontend clients, and test fixtures.

External planning anchors:

- Loco.rs planning should follow its documented separation of controllers, workers, mailers, tasks, scheduler, storage, cache, authentication, and WebSocket concerns.
- SeaORM planning should preserve a migration crate and reversible migration workflow; generated entities are implementation artifacts derived from the migration plan.
- Tauri 2 planning should treat desktop and mobile capability permissions explicitly, especially geolocation and system integration boundaries.
- SQLite WAL planning must preserve the single-writer model, fast transactions, bounded write frequency, and operational backup discipline.
