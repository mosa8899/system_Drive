# Darb (درب)

**Fair, open-source ride-hailing for drivers and riders.**

[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-Edition%202021-orange.svg)](https://www.rust-lang.org/)
[![Loco.rs](https://img.shields.io/badge/Loco.rs-0.16-blueviolet.svg)](https://loco.rs/)
[![Tauri](https://img.shields.io/badge/Tauri-2.x-24c8db.svg)](https://v2.tauri.app/)
[![Status](https://img.shields.io/badge/status-pre--release%20pilot-yellow.svg)](#project-status)

**العربية:** [README.ar.md](README.ar.md)

Darb is an open-source ride-hailing platform built around a simple promise to
drivers: **no commission on trip fares, fair dispatch, and transparent rules**.
Riders and drivers settle each trip directly with each other; the platform
coordinates booking, matching, tracking, safety, and disputes without taking
custody of ride money or taking a cut of the fare.

The project is developed in Libya first. The long-term goal is a platform that
other local markets can run and adapt freely under the MIT license.

**Author and maintainer:** [mosa8899](https://github.com/mosa8899) ·
**Repository:** [mosa8899/darb](https://github.com/mosa8899/darb)

---

## Why Darb exists

| Driver promise | How it is implemented |
|---|---|
| **No platform commission** | Payments are direct between rider and driver. The `payments` table enforces `commission_rate = 0` and `platform_collected_amount = 0` with database checks. The platform never holds ride money or pays drivers out. |
| **Direct settlement** | Cash, local transfer, or direct OnePay between the two parties, followed by a two-sided confirmation handshake and a dispute/evidence flow when answers conflict. |
| **Fair dispatch** | H3 cell queues (resolution 8) are partitioned by **gender and vehicle type**. Drivers are ordered by queue seniority with a deterministic tie-break. Geographic expansion changes only the cell, never the gender or vehicle type. |
| **Breaks are respected** | Prayer, fuel, lunch, and personal breaks are first-class states with administrator-managed policies, durations, and limits. A driver on break receives no new offers. |
| **Transparent rules** | Trip, payment, KYC, subscription, support, and dispute states are explicit state machines documented in [`docs/contracts.md`](docs/contracts.md). |

The detailed product and domain rules live in
[`docs/architecture.md`](docs/architecture.md) and
[`docs/contracts.md`](docs/contracts.md) (currently written in Arabic).

---

## Open-source impact

Darb is intended to be public infrastructure for local mobility, not a private
walled garden:

- **Drivers keep the fare.** The platform takes **no commission** on trips and
  never holds ride money. Direct settlement and zero commission are enforced in
  the data model, not just promised in the UI.
- **Free during the pilot.** The product direction is free access for drivers.
  The current backend requires either an active subscription or an active
  exemption to go online; administrators grant exemptions during the pilot, and
  paid MyPay activation is intentionally disabled.
- **Fair matching, not pay-to-win.** Queue priority is based on H3 cell,
  gender, vehicle type, and queue seniority. Drivers can take prayer, fuel,
  lunch, and personal breaks without losing their place unfairly.
- **Local ownership.** The MIT license lets drivers' cooperatives,
  municipalities, and small operators self-host, translate, and adapt the
  platform without permission or per-seat fees.
- **Honest security defaults.** Server-side authorization, Argon2id password
  hashing, JWT rotation with global revocation, encrypted in-trip chat,
  signed file access, and append-only audits.
- **Libya first.** The complexities of local phone numbers, Arabic RTL UI,
  weak networks, and direct local settlement are first-class concerns. The
  goal is a platform that starts in Libya and can be adapted by other local
  markets.

This is still a pre-release project: the backend is substantial, while the
frontends, mobile packaging, and community adoption are early. We prefer an
honest roadmap and real code over inflated claims.

---

## Project status

Darb is a **pre-release pilot** and a serious engineering work in progress, not a
finished app-store product.

- **Backend:** the most complete part. It provides the HTTP and WebSocket API,
  SQLite schema and migrations, authentication, matching, trip lifecycle,
  direct payments/disputes, KYC, subscriptions/exemptions, support, panic, file
  intents, and network integration tests.
- **Frontends:** three Tauri 2 reference clients (admin, customer, driver) are
  present and build successfully. They are early UIs and currently target
  desktop; mobile targets, mobile permissions/plugins (geolocation, push), and
  device testing are still to be done. Tauri 2 itself supports Android and iOS.
- **Driver pricing in the pilot:** the backend currently gates a driver going
  online on having an active subscription **or** an active exemption. During the
  free pilot, administrators grant exemptions to drivers. Paid MyPay activation
  is intentionally not wired until the provider contract is confirmed.
- **Paid activation:** MyPay checkout/webhooks are contract-blocked and disabled.
- **Push notifications:** device registration endpoints exist; an FCM/APNs
  sender is not included yet.
- **Documentation:** deep architecture and contract documents are in Arabic.
  English documentation for contributors is being expanded.

We would rather state these limits plainly than advertise features that are not
there yet.

---

## Features

### Identity and access

- Registration, login, refresh-token rotation, global session revocation,
  password reset through SMTP, rate limiting, and audit logs.
- Argon2id password hashing and JWT bearer authentication with role and
  `token_version` claims.
- Server-side RBAC using a permissions bitmask; hiding a button in the UI is
  never treated as authorization.

### Drivers and KYC

- Driver profile, vehicle details, KYC document upload, final approval/rejection,
  vehicle-change requests, and vehicle/KYC reset flows.
- Driver presence state machine (`offline`, `online_idle`,
  `dispatch_pending`, `assigned`, `on_break`, `on_trip`), heartbeat with grace
  window, location uploads, GPS batch recovery, and admin force-offline or
  move-to-back controls.
- Break policies for prayer, fuel, lunch, and personal breaks.

### Trips and dispatch

- Customer trip estimate and creation with server-side price snapshots,
  idempotency keys, and one-active-trip enforcement.
- Durable H3 ring-scan dispatch restricted to the matching gender and vehicle
  type, 30-second offers, accept/decline/timeout handling, continuation worker,
  and stale-matching recovery.
- Trip lifecycle: arrive, start, complete, cancel, rate, with WebSocket events
  delivered only to authorized participants.
- Encrypted in-trip conversation (AES-256-GCM at rest) with idempotent message
  delivery and offline outbox support in the clients.

### Direct payment, disputes, and safety

- Direct P2P payment handshake with customer and driver answers, server-side
  timeouts, conflict disputes, evidence references, admin assignment and
  resolution, and customer violation points.
- Support tickets, emergency/panic incidents, and signed file upload intents
  with short-lived signed access.

### Subscriptions and operations

- Subscription plan catalog by gender, vehicle type, duration, and price window.
- Admin exemptions, discounts, day credits, all audit-logged.
- Admin operational console for KYC, disputes, payments, subscriptions,
  settings, break policies, and monitoring.
- Persistent background jobs and recovery/rebuild of the RAM projection from
  durable state after restart.

---

## Architecture

```text
client-app (Tauri 2 + React 18 + TypeScript) ─┐
driver-app (Tauri 2 + React 18 + TypeScript) ─┼── HTTPS / WebSocket ──▶ backend/
admin-dashboard (Tauri 2 + React 18 + TS) ────┘                         Rust + Loco.rs 0.16
                                                                             + SeaORM 1.1
                                                                             + SQLite (WAL)
                             shared/ ── TypeScript contracts, enums, permissions, DTOs
```

| Path | Purpose |
|---|---|
| `backend/` | Rust API server (Loco.rs 0.16 + SeaORM 1.1 + SQLite WAL) |
| `backend/migration/` | 11 ordered SQLite migrations (`m01`–`m11`) |
| `backend/shared-runtime/` | Argon2id, JWT, hashing, shared runtime primitives |
| `admin-dashboard/` | Operator/admin Tauri 2 desktop console |
| `client-app/` | Rider Tauri 2 reference client |
| `driver-app/` | Driver Tauri 2 reference client |
| `shared/` | Shared TypeScript contracts, enums, permissions, fixtures |
| `docs/` | Architecture and executable contracts (Arabic) |

### Database schema

- 11 migrations covering identity/auth, settings and break policies, password
  reset, driver KYC and vehicle history, vehicle catalog and pricing, trips and
  dispatch, conversations/payments/disputes, subscriptions/MyPay, support and
  files, notifications/jobs/operations, and direct P2P operations.
- One SQLite database in WAL mode. `RAM` projections are a rebuildable
  acceleration layer; durable state is the source of truth after a restart.

---

## Tech stack

- **Backend:** Rust, [Loco.rs](https://loco.rs/) 0.16.4, [SeaORM](https://www.sea-orm.org/)
  1.1, SQLite (WAL), Axum 0.8, Tokio, Argon2, JWT, AES-256-GCM, H3 (`h3o`).
- **Desktop/mobile shell:** [Tauri 2](https://v2.tauri.app/) with the
  `stronghold`, `store`, and `websocket` plugins.
- **Frontend:** React 18, TypeScript 5, Vite 5, TanStack Query, Zustand,
  React Router.
- **Contract source of truth:** [`docs/contracts.md`](docs/contracts.md).

---

## Getting started

### Prerequisites

- Rust stable (Cargo; edition 2021)
- Node.js 20+ and npm (tested on Node 24)

### 1. Build the shared TypeScript contracts

```bash
npm ci --prefix shared
npm run build --prefix shared
```

### 2. Build or run a frontend client

```bash
npm ci --prefix client-app
npm run typecheck --prefix client-app
npm run build --prefix client-app

# Development (Tauri + Vite)
npm run dev --prefix client-app
npm run tauri --prefix client-app dev
```

The same commands work with `driver-app` and `admin-dashboard`.

### 3. Run the backend

Required environment variables:

- `JWT_SECRET` — at least 32 characters
- `CHAT_ENCRYPTION_KEY` — base64url encoding of exactly 32 bytes
- To seed the first administrator: `SUPER_ADMIN_EMAIL` and `SUPER_ADMIN_PASSWORD`
- For password-reset email: `SMTP_HOST`, `SMTP_USERNAME`, `SMTP_PASSWORD`,
  `SMTP_FROM`, `PASSWORD_RESET_URL`

The Loco binary reads `backend/.env` (if present) and then uses the
configuration in `backend/config/development.yaml`. The config has
`auto_migrate: false`, so create/migrate the schema first, then start the
server:

```bash
cd backend
# Export the required variables first (JWT_SECRET, CHAT_ENCRYPTION_KEY, ...)
cargo run -- db migrate
cargo run -- start
```

> The API defaults to `http://localhost:3000` in `backend/config/development.yaml`.
> Run the commands from `backend/`, because Loco resolves `config/` relative to
> the working directory.

### 4. Run backend tests and checks

```bash
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo fmt --all -- --check
```

Continuous integration runs these checks on every push and pull request.

---

## Documentation

- [`docs/architecture.md`](docs/architecture.md) — architecture narrative:
  roles, workflows, state machines, matching/queues, storage, security, risks,
  acceptance criteria.
- [`docs/contracts.md`](docs/contracts.md) — the executable contract: enums,
  DTOs, REST endpoints, WebSocket events, error catalog, FSM tables, ERD,
  transaction boundaries, fixtures, and acceptance tests.
- [`AGENTS.md`](AGENTS.md) — conventions used while developing the project.
- [`CONTRIBUTING.md`](CONTRIBUTING.md) — how to contribute.
- [`SECURITY.md`](SECURITY.md) — responsible disclosure.

---

## License and attribution

Darb is released under the [MIT License](LICENSE).

Copyright (c) 2026 [mosa8899](https://github.com/mosa8899) — original repository:
<https://github.com/mosa8899/system_Drive> (now
<https://github.com/mosa8899/darb>).

The MIT license allows anyone to use, copy, modify, merge, publish, distribute,
sublicense, and sell copies of the software, provided the copyright and license
notice are kept with the software. Attribution is appreciated and the original
author and repository should be credited when reusing the code.

## Contributing

Issues and pull requests are welcome. Please read
[`CONTRIBUTING.md`](CONTRIBUTING.md) first, and follow the
[Code of Conduct](CODE_OF_CONDUCT.md).
