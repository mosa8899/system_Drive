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
| `driver_subscription_exemptions_discounts.rs` | exemption grants/revoke + overlap guard + FSM §8.6 subscription transition (window-gated; flips `active`/`grace_period` only — admin grants never flip `pending_payment`), discount grants/expire + applicability, admin permission bit constants |
| `driver_subscription_day_credits_and_activation_policy.rs` | day-credit grant with dispute-ticket guard (`ERR_DAY_CREDIT_REQUIRES_DISPUTED_TRIP`), live-subscription `ends_at` extension from `max(now, ends_at)`, FIFO drain of older pending credits before each new grant, future-activation drain hook (MyPay), financial + auth audit |
| `driver_vehicle_change_and_kyc_reset_policy.rs` | vehicle change request FSM create/review (§8.8), append-only vehicle history, admin review queue |
| `driver_dispatch_eligibility_policy.rs` | pure dispatch predicates shared by matching + RAM projection: `parse_server_time`, `is_queue_eligible`, `subscription_is_eligible` (live FSM states or active exemption, §8.6) |
| `trip_creation_and_price_snapshot_policy.rs` | customer trip creation (§8.1): stateless re-quote at create, promo resolution (percentage/fixed_amount window+scope), `client_request_id` dedupe, `ERR_TRIP_ALREADY_ACTIVE` guard, durable price snapshot, `TripDto`/`TripCreateRequest` wire types |
| `dispatch_matching_and_offer_lifecycle_policy.rs` | durable dispatch matching (§8.2–8.3): ring scan 0..=3 over `active_h3_cell_8`, seniority order, single 30s `pending` offer, accept/decline/timeout FSM, `ERR_DISPATCH_CONFLICT`, driver demotion markers (`assigned`/`driver_decline`/`driver_timeout`), no-driver auto-cancel `no_driver_available`, `recover_stale_matching_trips` sweep (worker re-arms `matching` trips left without an offer), `DispatchEvent` descriptors for the WS hub |

## Internal Dependencies
Domain modules may import each other's pure helpers and the shared error type;
they never import controllers (direction is strictly controllers → domain).
Entities come from `crate::models::_entities`.

## Rules
- Files stay near the ~300-line ceiling; split by domain concern when exceeded.
  Known exception: `dispatch_matching_and_offer_lifecycle_policy.rs` (~575 lines)
  is kept monolithic while the durable-matcher transaction stays self-contained;
  split into accept/decline + matching files before the next phase.
- Every state transition writes audit rows inside the same transaction.
- Error codes are contract-canonical only (`ERR_EXEMPTION_ALREADY_ACTIVE`,
  `ERR_DISCOUNT_NOT_APPLICABLE`, `ERR_VEHICLE_KYC_RESET_REQUIRED`,
  `ERR_DRIVER_NOT_APPROVED`, `ERR_VALIDATION_FAILED`,
  `ERR_DAY_CREDIT_REQUIRES_DISPUTED_TRIP`, `ERR_TRIP_ALREADY_ACTIVE`,
  `ERR_DISPATCH_CONFLICT`, `ERR_INVALID_H3_CELL`).
- Dispatch matching is durable (direct SQLite scan inside the dispatch
  transaction), not a read of the RAM H3 queues — the domain must never depend
  on `runtime` (runtime → domain is the only allowed direction).
