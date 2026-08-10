# map.md — backend/src/domain

## Overview
Domain policy layer between HTTP controllers and SeaORM entities. Every FSM
transition, classification rule, and idempotency/authorization guard from
`docs/contracts.md` §8–§11 lives here so controllers stay transport-thin and
single-responsibility.

## Module Architecture Pattern
Pure-ish policy modules ("no axum types except HeaderMap in") exposing
`pub(crate)` async fns that accept `&AppContext`/transactions and return
`Result<_, StandardError>`. State invariants are enforced before any write;
side-effect writes happen inside explicit transactions opened by the policy.

## File Registry & Single Responsibilities
| file | responsibility |
| --- | --- |
| `driver_kyc_lifecycle_policy.rs` | KYC FSM guards, document completeness, admin decide, audit helper |
| `vehicle_catalog_pricing_and_estimation.rs` | decimal-safe fare quote, H3 pickup cell, active pricing card lookup |
| `subscription_plan_catalog_policy.rs` | plan/price window rules, driver-scope listing, admin upsert rules |
| `trip_conversation_membership_and_lifecycle.rs` | membership guard, lazy create, freeze rules |
| `trip_conversation_service.rs` | message persistence-before-broadcast, sequence, dedupe |
| `trip_message_aes_gcm_encryption.rs` | message body encryption at rest |
| `driver_subscription_exemptions_discounts_and_vehicle_changes.rs` | exemption grants/revoke + overlap guard, discount grants/expire + applicability, vehicle change request FSM create/review, vehicle/KYC reset seeding, vehicle history writes |

## Internal Dependencies
Domain modules may import each other's pure helpers and the shared error type;
they never import controllers (direction is strictly controllers → domain).
Entities come from `crate::models::_entities`.

## Rules
- Files stay near the ~300-line ceiling; split by domain concern when exceeded.
- Every state transition writes audit rows inside the same transaction.
- Error codes are contract-canonical only (`ERR_EXEMPTION_ALREADY_ACTIVE`,
  `ERR_DISCOUNT_NOT_APPLICABLE`, `ERR_VEHICLE_KYC_RESET_REQUIRED`,
  `ERR_DRIVER_NOT_APPROVED`, `ERR_VALIDATION_FAILED`).
