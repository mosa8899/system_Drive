# map.md — backend/src/features/trips/domain

| file | responsibility |
| --- | --- |
| `customer_trip_operational_actions_policy.rs` | rating and panic-incident invariants |
| `trip_cancellation_policy.rs` | cancellation FSM and queue re-entry |
| `trip_conversation_membership_and_lifecycle.rs` | conversation membership and freeze rules |
| `trip_conversation_service.rs` | encrypted message persistence and sequence |
| `trip_creation_and_price_snapshot_policy.rs` | trip creation and immutable price snapshot |
| `trip_lifecycle_stage_transition_policy.rs` | arrive/start/complete lifecycle FSM |
| `trip_message_aes_gcm_encryption.rs` | message encryption at rest |
