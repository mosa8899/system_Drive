# Contributing to Darb

Thank you for considering a contribution to Darb. This project wants to make
ride-hailing fair for drivers, and good engineering is part of that promise.

## Ground rules

- Be respectful and constructive. Read the [Code of Conduct](CODE_OF_CONDUCT.md).
- Security issues must be reported privately as described in
  [SECURITY.md](SECURITY.md), not in a public issue.
- By contributing, you agree that your contribution is licensed under the
  project's [MIT License](LICENSE).
- Keep the platform's core promises intact: no commission on trip fares, no
  platform custody of ride money, server-side authorization, and tenant/account
  isolation.

## Project map

- `backend/` — Rust API server (Loco.rs 0.16 + SeaORM 1.1 + SQLite WAL)
- `backend/migration/` — ordered SQLite migrations
- `backend/shared-runtime/` — shared Rust runtime helpers
- `shared/` — TypeScript contracts, enums, permissions, fixtures
- `admin-dashboard/` / `client-app/` / `driver-app/` — Tauri 2 + React clients
- `docs/architecture.md` and `docs/contracts.md` — the domain narrative and the
  executable contract (**written in Arabic**)

## Prerequisites

- Rust stable (Cargo, edition 2021)
- Node.js 20+ and npm

## Local setup

```bash
# Shared TypeScript contracts
npm ci --prefix shared
npm run build --prefix shared

# Each client
npm ci --prefix client-app
npm run typecheck --prefix client-app
npm run build --prefix client-app
```

For backend changes, set at least:

```bash
export JWT_SECRET='at-least-32-characters-long-secret-value'
export CHAT_ENCRYPTION_KEY='base64url-of-exactly-32-bytes'
```

Integration tests start isolated local servers and temporary SQLite databases;
they do not need a running production database.

## Checks before opening a pull request

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

npm ci --prefix shared && npm run build --prefix shared
for app in admin-dashboard client-app driver-app; do
  npm ci --prefix "$app"
  npm run typecheck --prefix "$app"
  npm run build --prefix "$app"
done
```

## Engineering rules

1. **Tests come with behavior changes.** Backend changes must include automated
   tests covering happy path, authorization, invalid state/input, and
   idempotency/concurrency where relevant.
2. **Network contracts need end-to-end tests.** REST/WebSocket changes should
   be verified against an isolated server process, including wire envelopes and
   authorization.
3. **Migrations are append-only.** Never reorder or rewrite an applied migration.
4. **The server is the security boundary.** UI hiding is not authorization.
   Validate inputs and permissions in Rust.
5. **Keep money direct.** Do not introduce platform custody of ride fares,
   commission on trips, or wallet/escrow behavior.
6. **Keep changes focused.** Avoid unrelated refactors, formatting churn, or
   speculative abstractions.
7. **Never commit secrets, real credentials, or production data.** Use
   environment variables and temporary test data only.
8. **English documentation first.** New public documentation should be written
   in English; Arabic translations and the existing Arabic deep docs are
   welcome alongside it.

## Commit messages and pull requests

- Use short, imperative, descriptive commit messages (for example
  `fix(dispatch): expire stale offers on startup`).
- Describe **what changed, why, and how it was tested** in the pull request.
- Link the issue or contract section when applicable.
- Do not claim tests passed unless you actually ran them.

## Reporting bugs

Use the issue templates on GitHub. Include the affected app/component, exact
steps to reproduce, expected vs actual behavior, logs without secrets, and the
commit hash or version.
