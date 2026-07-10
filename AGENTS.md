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
│   ├── controllers/          # Auth, health, error handlers
│   ├── domain/               # Domain logic (future phases)
│   ├── models/               # SeaORM entities + _entities/
│   └── runtime/              # RAM projections (future phases)
├── migration/
│   ├── m01_identity_auth.rs          # users, refresh_tokens, auth_audit_log
│   ├── m02_settings_break_policies_recovery.rs  # settings, break_policies, recovery
│   └── m03_password_reset_tokens.rs             # hashed, single-use password reset tokens
├── shared-runtime/          # Argon2id, JWT, SHA-256 helpers
└── config/                  # Loco environment configs

shared/                      # TypeScript: enums, errors, permissions, contracts, fixtures
client-app/                  # Tauri 2 + React — future phase
driver-app/                  # Tauri 2 + React — future phase
admin-dashboard/            # Tauri 2 + React — future phase
docs/                        # contracts.md + architecture.md
```

Each top-level app directory will have its own `Cargo.toml` wrapper in future phases.

## Current Scope (Phase 1 — Complete)
- `shared` includes all canonical enums, error catalog, permissions bitmask, auth DTOs, envelopes, and fixtures from `docs/contracts.md` §2–§4, §7, §12.
- `backend/migration/` covers identity/auth, hashed password-reset tokens, and settings/break-policies tables from §9 with WAL mode and an opt-in super_admin seed.
- `backend/shared-runtime/` provides Argon2id hashing, JWT issue/verify (access + refresh), and SHA-256 fingerprint helpers.
- `backend/controllers/` implements auth (register/login/refresh/logout/session/password-reset), auth rate limits and audit records, and health (live/ready) endpoints with `StandardError` response rendering.
- `backend/models/` defines 8 SeaORM entities matching the phase 1 ERD tables.
- `client-app`, `driver-app`, and `admin-dashboard` are outside this phase; Tauri apps are not yet scaffolded.
- All auth DTOs mirror `shared/src/contracts/` exactly; no field or enum is invented outside `contracts.md`.

## Validation Targets
- `cargo check --manifest-path backend/Cargo.toml`
- `cargo test --manifest-path backend/Cargo.toml`
- `cargo clippy --manifest-path backend/Cargo.toml`
- `npm --prefix shared run build`

## Conventions
- Keep files focused and under roughly 300 lines when creating new modules.
- Prefer surgical edits over broad refactors unless the current structure is broken.
- Reuse `shared/` for contracts and UI primitives instead of duplicating types.
- Keep frontend routing simple and Tauri-friendly by using `HashRouter` where needed.
- Use secure storage for admin tokens; avoid `localStorage` for auth secrets.
- Require `JWT_SECRET` (32+ chars) and `CHAT_ENCRYPTION_KEY` (base64url encoding of exactly 32 bytes) in every runtime environment; password reset also requires SMTP_HOST, SMTP_USERNAME, SMTP_PASSWORD, SMTP_FROM, and PASSWORD_RESET_URL.
