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
│   ├── controllers/          # Auth, health, admin ops (settings, break policies, KYC,
│   │                         #   subscription plans, vehicle catalog, exemptions/discounts,
│   │                         #   vehicle-change review), driver profile/documents/vehicle-change,
│   │   │                     #   trip conversation + websocket
│   │   └── (see controllers/map.md for the full file registry)
│   ├── domain/               # Policy modules: KYC lifecycle, vehicle pricing/estimation,
│   │                         #   subscription-plan catalog, trip conversation, message encryption,
│   │                         #   subscription exemptions/discounts, vehicle-change & KYC reset
│   │   └── (see domain/map.md for the full registry)
│   ├── models/               # SeaORM entities + _entities/
│   └── runtime/              # RAM projections + durable rebuilder
├── migration/
│   └── src/m01..m10          # identity/auth, settings+recovery, password reset, KYC,
│                             #   vehicle catalog+pricing, trips+dispatch, conversations+payments,
│                             #   subscriptions+mypay, support+panic+files, notifications+jobs
├── shared-runtime/          # Argon2id, JWT, SHA-256 helpers
└── config/                  # Loco environment configs

shared/                      # TypeScript: enums, errors, permissions, contracts, fixtures
client-app/                  # Tauri 2 + React — future phase
driver-app/                  # Tauri 2 + React — future phase
admin-dashboard/            # Tauri 2 + React — future phase
docs/                        # contracts.md + architecture.md
```

Each top-level app directory will have its own `Cargo.toml` wrapper in future phases.

## Current Scope (Phases 1–9 — In Progress)
- Phases 1–8 implemented: shared contracts/enums/fixtures, migrations m01–m10, Argon2id/JWT runtime, auth + rate limits, health, settings/break policies with masked secrets + audit, trip conversation (REST + websocket, AES-GCM at rest, membership guards), vehicle catalog & pricing with fallback-geodesic estimates, subscription plan catalog (scoped by gender+vehicle_type with immutable price windows), driver profile/KYC lifecycle with document completeness + background-check gating.
- Phase 9 implemented: driver subscription **exemptions** (grant/revoke with overlap guard → `ERR_EXEMPTION_ALREADY_ACTIVE`, unapproved driver → `ERR_DRIVER_NOT_APPROVED`), subscription **discount grants** (grant/expire, scope target required, `active` plan guard → `ERR_DISCOUNT_NOT_APPLICABLE`, percentage bound (0,100]), and **driver vehicle change requests** (driver list/create, one-pending guard, admin review approve/reject at `/api/v1/admin/vehicle-kyc-reset-requests/{id}/review` writing append-only `driver_vehicle_history`).
- Paid MyPay checkout/webhook remains contract-blocked (§14); only the non-paid subscription paths are live.
- `client-app`, `driver-app`, and `admin-dashboard` are outside this phase; Tauri apps are not yet scaffolded.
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
