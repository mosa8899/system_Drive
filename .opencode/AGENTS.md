# AGENTS.md - Project Configuration

## Tech Stack
- **Backend**: Rust + Loco.rs 0.16.4 + SeaORM 1.1 + SQLite (WAL mode)
- **Frontend**: React 18 + TypeScript + Vite + Tauri 2.x
- **Auth**: JWT + Argon2id passwords
- **Shared**: TypeScript contracts, enums, fixtures, and UI primitives

## Workspace Layout
```
backend/
├── app/                # Loco app entry, controllers, domain, views
├── entity/             # SeaORM entities
├── migration/          # Core schema + super admin seed
├── shared-runtime/     # Password, JWT, SQLite bootstrap helpers
└── config/             # Environment-specific Loco config

client-app/             # Tauri 2 + React shell for customers
driver-app/             # Tauri 2 + React shell for drivers
admin-dashboard/        # Tauri 2 + React admin login + overview placeholder
shared/                 # Shared contracts, enums, fixtures, UI primitives
docs/                   # Backlog documents
```

Each top-level app directory now also has its own `Cargo.toml` wrapper so `cargo run` can be issued from داخل the folder without falling back to the repository workspace root.

## Current Scope
- `client-app` renders a white screen with centered `قريباً`.
- `driver-app` renders a white screen with centered `قريباً`.
- `admin-dashboard` performs real login against the backend, stores JWT in Stronghold, and routes to a protected overview page that shows `قريباً`.
- `backend` exposes `POST /api/v1/auth/login`, `POST /api/v1/auth/refresh`, `POST /api/v1/auth/logout`, and `GET /api/v1/health/ready`.
- The super admin bootstrap account is seeded automatically with:
  - Email: `mosamosamosa977@gmail.com`
  - Password: `Mosamosa8899@`
  - Role: `super_admin`

## Validation Targets
- `cargo check --manifest-path Cargo.toml`
- `cargo check --manifest-path backend/Cargo.toml`
- `cargo check --manifest-path client-app/Cargo.toml`
- `cargo check --manifest-path driver-app/Cargo.toml`
- `cargo check --manifest-path admin-dashboard/Cargo.toml`
- `npm run build:shared`
- `npm run build:client`
- `npm run build:driver`
- `npm run build:admin`

## Conventions
- Keep files focused and under roughly 300 lines when creating new modules.
- Prefer surgical edits over broad refactors unless the current structure is broken.
- Reuse `shared/` for contracts and UI primitives instead of duplicating types.
- Keep frontend routing simple and Tauri-friendly by using `HashRouter` where needed.
- Use secure storage for admin tokens; avoid `localStorage` for auth secrets.
