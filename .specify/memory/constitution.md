<!-- Sync Impact Report
Version change: N/A → 1.0.0
Modified principles: N/A (initial creation)
Added sections: Core Principles (10), Technology Stack, Development Workflow, Governance
Removed sections: N/A
Templates requiring updates:
  - .specify/templates/plan-template.md ✅ already aligns (Constitution Check section present)
  - .specify/templates/spec-template.md ✅ already aligns (requirements format compatible)
  - .specify/templates/tasks-template.md ✅ already aligns (phase structure compatible)
  - .specify/templates/checklist-template.md ✅ already aligns (generic checklist)
Follow-up TODOs: None
-->

# Ride-Hailing Platform Constitution

> Non-negotiable rules that govern all development work.
> Violations must be flagged and fixed before merging.

## Core Principles

### I. Spec-First Principle

Every feature MUST have a written specification before any code is written. Create or update the relevant spec in `docs/planning/`. Get spec reviewed before writing implementation code. Spec MUST include: purpose, interface, and acceptance criteria.

**Rationale**: Specifications force clarity before implementation, reducing wasted effort and scope creep.

### II. Gate-Governed Progression

No phase starts until the previous phase's gate checklist is fully satisfied. Each phase has explicit gate criteria (see `PHASE*_DETAILED_PLAN.md`). Gate review is required before advancing. Partial completion is NOT accepted for gate passage.

**Rationale**: Phased gates prevent technical debt accumulation and ensure each layer is solid before building upon it.

### III. Single Source of Truth

Database schema is defined in code via SeaORM entities and migrations. Manual database changes are prohibited. All schema changes MUST go through migrations. Generated entity files MUST NOT be hand-edited.

**Rationale**: Code-defined schema ensures version control, reproducibility, and prevents drift between environments.

### IV. Security-First

Security is not optional. All passwords MUST be hashed with Argon2id (not bcrypt, not SHA). All API endpoints (except login and register) require JWT authentication. Input validation MUST be present on every endpoint. SQL injection protection via parameterized queries is mandatory. No secrets in code — use environment variables.

**Rationale**: Ride-hailing platforms handle financial data and personal location information; security breaches have severe consequences.

### V. Type Safety

Zero tolerance for `any` types in TypeScript. Zero tolerance for `unwrap()` in Rust without error handling. TypeScript: strict mode, no `as` casts unless validated. Rust: use `?` operator, proper error types, avoid panics. Shared types in `shared/` are the contract between frontend and backend.

**Rationale**: Type safety catches entire categories of bugs at compile time rather than runtime.

### VI. Documentation Debt Prevention

Every PR MUST include or update relevant documentation. New feature → update `ROADMAP.md`. Schema change → update `ARCHITECTURE.md`. Architecture decision → add to `DECISIONS.md`. Convention change → update `CONVENTIONS.md`.

**Rationale**: Documentation debt compounds silently; small updates per PR prevent large rewrites later.

### VII. AI Agent Governance

AI agents follow `AGENTS.md` rules. Never generate code outside specified scope. Read `AGENTS.md` at session start. One task at a time — no parallel speculative generation. Ask for clarification when requirements are ambiguous. Never delete or modify files outside the task scope. Commit only when explicitly instructed.

**Rationale**: AI agents are powerful but must operate within strict boundaries to prevent unintended architectural changes.

### VIII. Testing Requirements

All API endpoints MUST have tests. Unit tests for models and business logic. Integration tests for API endpoints. Frontend: basic smoke test (app renders).

**Rationale**: Tests are the safety net that enables confident refactoring and feature addition.

### IX. Code Review

No code merges to `main` without review. Rust: `cargo clippy` + `cargo test` MUST pass. TypeScript: `tsc --noEmit` + `eslint` MUST pass. Architecture changes require architecture review. Database migrations require schema review.

**Rationale**: Code review catches issues automated checks miss and spreads knowledge across the team.

### X. Environment Parity

Development and production environments MUST use the same database technology. No switching between SQLite (dev) and PostgreSQL (prod). If production needs change, migrate properly with zero downtime.

**Rationale**: Environment differences cause "works on my machine" bugs that are expensive to debug in production.

## Technology Stack

**Backend**: Rust + Loco.rs + SeaORM + SQLite (WAL mode)
**Frontend**: Tauri 2.x + React 18 + TypeScript + Vite
**Auth**: JWT (Argon2id passwords)
**Geospatial**: H3 resolution 8 hexagon grid for proximity queries
**Real-time**: WebSocket via Axum native ws + tokio broadcast channels
**Financial**: rust_decimal for all monetary calculations (never floats)

## Development Workflow

**Architecture**: Modular monolith with bounded modules (`api_admin/`, `api_driver/`, `api_customer/`)
**RBAC**: Two-layer system — `require_auth` middleware + `RequireRole<ROLE>` extractor
**Database**: Single source of truth via SeaORM entities + reversible migrations
**Background Jobs**: Loco.rs `BackgroundAsync` workers (in-process Tokio tasks)
**Configuration**: Dynamic `system_settings` singleton table (not hardcoded constants)
**Financial Processing**: Atomic DB transactions for all payment operations

## Governance

This constitution supersedes all other development practices when conflicts arise. Amendments require: (1) documented rationale, (2) version bump per semver rules, (3) propagation check across all templates and dependent files. All PRs and reviews MUST verify compliance with these principles. Complexity MUST be justified in `docs/governance/DECISIONS.md`. Use `.opencode/AGENTS.md` for runtime development guidance.

**Version**: 1.0.0 | **Ratified**: 2026-06-25 | **Last Amended**: 2026-06-28
