# map.md — backend/migration/src

## Overview

This directory owns the ordered SQLite schema history for the backend. Each migration is append-only in sequence and must preserve the durable contract in `docs/contracts.md`.

## Module Architecture Pattern

Migration-first schema evolution with one focused migration per bounded product phase. Migrations expose `up` and `down` through SeaORM's `MigrationTrait`; application entities are generated from the resulting schema.

## Exposed APIs & Hooks

`Migrator::migrations()` returns the ordered migration list consumed by Loco startup, isolated integration tests, and database tooling. Each migration exposes SeaORM `MigrationTrait::up` and `MigrationTrait::down`.

## Internal Dependencies

Migrations depend on `sea_orm_migration` and reference tables created by earlier migrations. They do not import controllers, domain policies, runtime state, or frontend contracts.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `m01_identity_auth.rs` | users, refresh tokens, and authentication audit schema |
| `m02_settings_break_policies_recovery.rs` | settings, break policies, and recovery metadata |
| `m03_password_reset_tokens.rs` | password reset token storage |
| `m04_identity_constraints_and_driver_kyc.rs` | driver profile, KYC, documents, and vehicle history schema |
| `m05_vehicle_catalog_and_pricing.rs` | vehicle catalog, pricing cards, and promotions |
| `m06_trips_dispatch_and_tracking.rs` | trips, dispatch offers, queues, locations, breaks, and ratings |
| `m07_conversations_payments_and_disputes.rs` | trip conversations, direct payment handshakes, disputes, and financial audit |
| `m08_subscriptions_and_mypay.rs` | subscription plans, subscriptions, exemptions, discounts, credits, and MyPay records |
| `m09_support_panic_and_files.rs` | support, panic, file metadata, and file-access audit |
| `m10_notifications_jobs_and_operations.rs` | notifications, jobs, email, routing cache, rate limits, and monitoring |
| `m11_direct_p2p_payment_operations.rs` | Direct P2P visibility access audit and customer violation points |
| `lib.rs` | ordered `Migrator` registration |

## Rules

- Never reorder or rewrite an applied migration.
- Every new table requires explicit indexes, foreign keys, and a clean-SQLite migration assertion.
- Migration SQL must not store payment money or binary file contents.
