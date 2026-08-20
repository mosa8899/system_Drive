# map.md — backend/src/features/payments/controllers

| file | responsibility |
| --- | --- |
| `direct_p2p_payment_handshake_actions.rs` | customer and driver payment answers |
| `admin_direct_p2p_dispute_operations.rs` | dispute and payment-console operations |
| `direct_p2p_payment_handshake_actions.rs` | customer and driver payment answers |
# map.md — backend/src/features/payments/domain

| file | responsibility |
| --- | --- |
| `direct_p2p_payment_handshake_and_dispute_policy.rs` | payment answer FSM |
| `direct_p2p_payment_handshake_validation_policy.rs` | participant and proof validation |
| `direct_p2p_payment_handshake_timeout_policy.rs` | timeout sweep |
| `direct_p2p_payment_event_projection_policy.rs` | committed event projections |
| `direct_p2p_dispute_creation_and_retention_policy.rs` | dispute creation and retention |
| `direct_p2p_dispute_management_policy.rs` | admin dispute decisions |
| `direct_p2p_customer_violation_points_policy.rs` | violation evidence and threshold |
| `direct_p2p_customer_account_suspension_policy.rs` | suspension and reactivation |
