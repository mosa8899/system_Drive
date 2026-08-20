# map.md — backend/src/controllers

## Overview
HTTP controller layer for the Loco.rs backend. Each module owns one bounded REST
surface and delegates all business rules to `src/domain/*_policy.rs` modules;
controllers never embed domain decisions, only transport shaping (auth headers,
JSON envelopes, `StandardError` mapping).

## Module Architecture Pattern
Thin axum handlers over domain policy modules. Every response is wrapped in
`ApiSuccessEnvelopeDTO { data, request_id }`; every failure goes through
`StandardError` so wire codes match `docs/contracts.md` §7 exactly.

## File Registry & Single Responsibilities
| file | responsibility |
| --- | --- |
| `auth/` | registration, login, refresh rotation, logout, session, password reset |
| `error.rs` | `StandardError` → HTTP envelope with contract error codes |
| `health.rs` | unversioned `/health/live` + `/health/ready` |
| `administrative_settings_management.rs` | settings list/patch with masked secrets + audit |
| `administrative_break_policy_management.rs` | break policy CRUD/disable with audit |
| `vehicle_catalog_pricing.rs` | vehicle types, pricing cards, promotions, customer trip estimate |
| `subscription_plan_catalog_management.rs` | subscription plan admin CRUD + driver plan listing |
| `driver_kyc_profile_management.rs` | driver profile, documents, KYC submit + admin review/final approval |
| `trip_conversation.rs` | trip conversation REST + websocket upgrade |
| `driver_vehicle_change_requests.rs` | driver-side vehicle change request list/create (§5.3) |
| `driver_subscription_day_credits.rs` | driver active-subscription read (live states `active`/`grace_period`/`exempted`/`overridden`, window-gated derived `exempted` facade §4.2) + admin day-credit grant endpoint (§5.4, MANAGE_DRIVERS 8) |
| `admin_driver_subscription_exemptions_and_vehicle_resets.rs` | admin exemptions (512), discounts (1024), vehicle-kyc-reset review + vehicle history (2048) |
| `admin_subscription_ops_dto.rs` | wire DTOs for the admin exemptions/discounts/vehicle surfaces (keeps handler file under the ~300-line ceiling) |
| `customer_trip_creation.rs` | `customer.tripCreate` (POST `/api/v1/customer/trips`): customer role guard, domain create, broadcasts `dispatch.ride_request`/`trip.cancelled` |
| `customer_trip_tracking_and_history.rs` | `customer.getActiveTrip`, `customer.getTrip`, `customer.listTripHistory`, `customer.cancelTrip` (§5.2): membership-guarded reads, `CustomerActiveTripResponseDTO` with post-assignment driver contact block, idempotent cancellation |
| `../features/trips/controllers/customer_and_driver_trip_operational_actions.rs` | customer trip rating plus customer/driver panic activation |
| `../features/support/controllers/customer_and_driver_support_ticket_operations.rs` | owner-only customer/driver support-ticket operations |
| `../features/notifications/controllers/native_push_device_registration.rs` | authenticated push-device registration and revocation |
| `driver_dispatch_offers.rs` | `driver.acceptDispatchOffer`/`driver.declineDispatchOffer` (POST `/api/v1/driver/dispatch-offers/{offer_id}/accept|decline`): `kyc::current_driver`, publishes assignment/status/cancellation events, decline continues matching |
| `driver_trip_tracking_and_history.rs` | `driver.getActiveTrip`, `driver.getTrip`, `driver.listTripHistory`, `driver.markTripArrived`, `driver.startTrip`, `driver.completeTrip` (§5.3): `DriverActiveTripDTO`, lifecycle FSM delegation, idempotent replay, event broadcast |
| `driver_presence_status_and_location.rs` | `driver.getStatus`, `driver.updateStatus` (PATCH), `driver.publishLocation`, `driver.publishBatchLocation` (§5.3): presence FSM, location persist + H3 cell movement, `DriverStatusDto`, shared ingest path for REST + WS |
| `direct_p2p_payment_handshake_actions.rs` | customer/driver payment-handshake answers, proof references, idempotent response projection, and payment event publication (§5.2/§5.3/§8.5) |
| `admin_direct_p2p_dispute_operations.rs` | dispute list/assign/resolve and Direct P2P payment-console projections with visibility audit (§5.4/§8.10) |
| `admin_customer_violation_points_operations.rs` | customer violation evidence, suspension, reactivation, and reset routes (§5.4/§17) |
| `file_object_upload_operations.rs` | `files.createUploadIntent`, `files.completeUpload`, `files.createSignedAccess` (§5.6): checksum/retention validation, pending→clean, signed URL + `file_access_audit` (§9.8/§10) |
| `trip_conversation.rs` | trip conversation REST + websocket upgrade; WS session handles `trip.message_send`, `driver.location`, `driver.heartbeat`, `driver.status`, `trip.cancel` with dual rate-limit buckets (non-location 60/min, location 30/min) |
| `routes.rs` | one `Routes` collection per bounded surface, merged in `all_routes()` (incl. `trip_dispatch_routes()`, `trip_tracking_routes()`, `driver_presence_and_location_routes()`, `file_object_routes()`) |

## Internal Dependencies
Controllers import only: `crate::controllers::error::StandardError`,
`crate::controllers::auth::authentication_security_and_password_recovery`
(auth identity + permission masks), `crate::domain::*` policy modules, and
`crate::models::_entities`. No controller imports another controller's handlers.

## Rules
- Permission bits come from `docs/contracts.md` §3; never invent codes.
- New endpoints require a domain policy module first, then registration in
  `routes.rs`, then an entry in this registry.
- DTOs mirror `shared/src/contracts` field names exactly.
