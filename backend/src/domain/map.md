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
| `driver_dispatch_eligibility_policy.rs` | dispatch predicates and durable eligibility reads shared by matching, presence, and RAM projection: `parse_server_time`, `is_queue_eligible`, `subscription_is_eligible`, subscription-state and heartbeat helpers |
| `trip_creation_and_price_snapshot_policy.rs` | customer trip creation (§8.1): stateless re-quote at create, promo resolution (percentage/fixed_amount window+scope), `client_request_id` dedupe, `ERR_TRIP_ALREADY_ACTIVE` guard, durable price snapshot, `TripDto`/`TripCreateRequest` wire types |
| `dispatch_matching_and_offer_timeout_policy.rs` | durable dispatch matching (§8.2): ring scan 0..=3 over `active_h3_cell_8`, seniority order, single 30s `pending` offer, no-driver auto-cancel `no_driver_available`, and `DispatchEvent` descriptors for the WS hub |
| `dispatch_offer_accept_decline_policy.rs` | offer accept/decline FSM (§8.2–8.3): accept pins `matching → driver_assigned` (idempotent replay for same driver, else `ERR_DISPATCH_CONFLICT`) with `assigned` queue marker preserving `queue_joined_at`; decline demotes to back of queue (`driver_decline` marker) and returns the trip id for continued matching |
| `dispatch_offer_timeout_and_stale_matching_recovery_policy.rs` | continuation-worker policy for expiring pending offers, restoring timed-out drivers, and re-arming stale matching trips |
| `trip_lifecycle_stage_transition_policy.rs` | driver lifecycle FSM (§8.1): `mark_arrived`, `start_trip`, `complete_trip` with idempotent replay, assigned-driver guard, `ERR_TRIP_INVALID_STATE`; completion opens payment handshake `pending_customer` + freezes conversation (§8.4, §8.5) + emits `payment.awaiting_customer_answer` + `trip.conversation_frozen`; shared `freeze_conversation` helper reused by cancellation |
| `trip_cancellation_policy.rs` | customer/driver cancel FSM (§8.1, §8.3, §8.4, §11): cancellable from `matching`/`driver_assigned`/`arrived` only (`in_progress` → `ERR_TRIP_INVALID_STATE`); expires pending dispatch offers, restores driver to `online_idle` preserving or stamping `queue_joined_at` per fault policy, freezes conversation, broadcasts `trip.cancelled` |
| `driver_presence_status_and_heartbeat_policy.rs` | driver presence FSM (§8.3): `update_status` with go-online guard (`ERR_DRIVER_NOT_APPROVED`, `ERR_SUBSCRIPTION_EXPIRED`), break start/end with policy validation + queue re-entry, heartbeat refresh; `DriverStatusDto` assembly (§4.1), `driver_by_user` helper |
| `driver_location_and_h3_cell_movement_policy.rs` | location ingest + H3 queue cell movement (§8.3, §8.11, §11): durable `location_snapshots`, authorized `driver.location` + `trip.eta` broadcast during active trips, cross-cell queue move with debounce (45s + 5 consecutive samples), `DriverH3CellMovementTracker` RAM state |
| `direct_p2p_payment_handshake_and_dispute_policy.rs` | customer/driver answer FSM, transaction orchestration, and post-commit payment events (§8.5/§10) |
| `direct_p2p_payment_handshake_validation_policy.rs` | answer normalization, participant/state guards, transfer-proof requirements, and shared handshake field validation |
| `direct_p2p_payment_handshake_timeout_policy.rs` | server-time expiry of stale payment handshakes, dispute opening, and committed timeout events |
| `direct_p2p_dispute_creation_and_retention_policy.rs` | one-ticket dispute creation, terminal payment state, conversation retention, and payment financial-audit rows |
| `direct_p2p_dispute_management_policy.rs` | admin dispute assignment/resolution, Direct P2P payment listing, and visibility audit (§8.10/§9.6/§10) |
| `direct_p2p_customer_violation_points_policy.rs` | append-only violation evidence, threshold calculation, and automatic suspension delegation (§17) |
| `direct_p2p_customer_account_suspension_policy.rs` | customer suspension/reactivation, token invalidation, refresh-token revocation, and reset markers (§17) |
| `../features/trips/domain/customer_trip_operational_actions_policy.rs` | completed-trip rating and participant-bound panic invariants |
| `../features/support/domain/support_ticket_lifecycle_policy.rs` | ticket ownership, encrypted messages, reply idempotency, and reopen rules |
| `../features/notifications/domain/push_device_registration_policy.rs` | token fingerprinting, ownership guard, and revocation |
| `../features/files/domain/file_object_intent_policy.rs` | upload intent, pending→clean, retention mapping, checksum guards, signed-access audit (§5.6/§9.8/§10) |

## Internal Dependencies
Domain modules may import each other's pure helpers and the shared error type;
they never import controllers (direction is strictly controllers → domain).
Entities come from `crate::models::_entities`.

## Rules
- Files stay near the ~300-line ceiling; split by domain concern when exceeded.
- Every state transition writes audit rows inside the same transaction.
- Error codes are contract-canonical only (`ERR_EXEMPTION_ALREADY_ACTIVE`,
  `ERR_DISCOUNT_NOT_APPLICABLE`, `ERR_VEHICLE_KYC_RESET_REQUIRED`,
  `ERR_DRIVER_NOT_APPROVED`, `ERR_VALIDATION_FAILED`,
  `ERR_DAY_CREDIT_REQUIRES_DISPUTED_TRIP`, `ERR_TRIP_ALREADY_ACTIVE`,
  `ERR_DISPATCH_CONFLICT`, `ERR_INVALID_H3_CELL`).
- Dispatch matching is durable (direct SQLite scan inside the dispatch
  transaction), not a read of the RAM H3 queues — the domain must never depend
  on `runtime` (runtime → domain is the only allowed direction).
| `direct_p2p_payment_event_projection_policy.rs` | contract-safe payment event payload projection for committed answer, dispute, and timeout outcomes |
