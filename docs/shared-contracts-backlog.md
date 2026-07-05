---
task_id: SHAR-01
component: Canonical Enums
priority: High
status: Todo
estimated_hours: 8
---
# SHAR-01 - Define Canonical Domain Enums and FSM Contracts

## Description
Create the shared enum source of truth for trip, payment, driver, subscription, KYC, dispute, exemption, actor, value, gender, and provider states.

## Technical Specifications
- Generate Rust and TypeScript enums: `TripStatus`, `TripPaymentStatus`, `DriverStatus`, `DriverStatusReason`, `DriverBreakType`, `UserRole`, `SubscriptionPlan`, `SubscriptionStatus`, `CashHandshakeStatus`, `PaymentStatus`, `PaymentMethod`, `DisputeReason`, `DisputeStatus`, `CancellationReason`, `Gender`, `RegistrationStatus`, `DocType`, `CheckStatus`, `VerificationStatus`, `ExemptionType`, `ExemptionReasonType`, `PaymentProvider`, `ActorType`, `ValueType`.
- Preserve FSM invariants: cash splits at `trip_completed`; subscription expiry during `on_trip` does not interrupt the trip; break timeout forces offline independently of doc/sub status.
- Keep values wire-stable and lowercase snake_case.

## Acceptance Criteria
```gherkin
Given generated shared enum packages
When backend and Tauri apps import state values
Then all persisted, JSON, and WebSocket values match the canonical wire strings
```

---
task_id: SHAR-02
component: Auth Contracts
priority: High
status: Todo
estimated_hours: 7
---
# SHAR-02 - Consolidate Authentication and Registration Schemas

## Description
Define request/response schemas for customer and driver auth flows with consistent JWT-facing user payloads.

## Technical Specifications
- Cover `POST /api/v1/auth/register`, `/login`, `/refresh`, `/logout`, `/password-reset-request`, `/password-reset`, and `/auth/register/driver`.
- Customer registration requires only `email`, `password`, `password_confirmation`, `phone`, and mandatory `gender`; customer `full_name` is optional profile data after signup and must not block account creation.
- Driver registration requires full personal and professional profile data before review: `full_name`, `age`, `gender`, primary phone, backup phone, supported Libyan network labels for each phone (`almadar`, `libyana`, or both where applicable), vehicle type, vehicle plate/metadata, and eight required document uploads.
- Driver payment/subscription access is locked until the admin KYC workflow manually approves the file; a driver cannot start MyPay subscription checkout before `registration_status=approved`.
- Error coverage: `ERR_AUTH_EMAIL_EXISTS`, `ERR_AUTH_PHONE_EXISTS`, `ERR_AUTH_INVALID_CREDENTIALS`, `ERR_AUTH_RATE_LIMITED`, `ERR_VALIDATION_FAILED`.
- JWT payload must preserve `sub`, `role`, `gender`, `token_version`, `exp`, `iat`.

## Acceptance Criteria
```gherkin
Given a client submits registration data
When the shared schema validates the payload
Then only valid role, gender, email, phone, and password shapes reach backend auth handlers
```

---
task_id: SHAR-03
component: Customer Trip Contracts
priority: High
status: Todo
estimated_hours: 8
---
# SHAR-03 - Define Customer Booking, Estimate, and Trip Schemas

## Description
Create compact shared contracts for customer estimates, trip creation, active trip recovery, cancellation, rating, and location relay.

## Technical Specifications
- Cover `POST /api/v1/customer/estimate`, `/customer/trips`, `/customer/location`, `/customer/trips/:id/cancel`, `/rate`, `GET /customer/trips`, and `/customer/trips/active`.
- Include `vehicle_type_id`, `GeoPoint`, `Gender`, `VehicleTypeInfo`, `TripStatus`, `CashHandshakeStatus`, verified assigned-driver phone visibility, and LYD-facing fare fields.
- Estimate and matching contracts enforce strict gender segregation: female customers may be matched only to female drivers, and male customers may be matched only to male drivers. The selected matching gender is copied into the trip snapshot and H3 dispatch query.
- Enforce stateless estimate refresh when older than 2 minutes; `ERR_TRIP_ALREADY_ACTIVE`; `ERR_TRACKING_PRIVACY_GUARD` outside allowed trip states.
- Location relay is allowed only during `driver_assigned` and `arrived`.
- Customer and driver active-trip contracts expose cellular call metadata only as verified phone numbers for system dialer handoff; no WebRTC/VoIP session ids, tokens, or signalling payloads are allowed.
- Include fare breakdown contracts with pre-discount, promo discount, and final LYD totals; no wallet top-up/list contracts exist in the product.

## Acceptance Criteria
```gherkin
Given a customer has an active trip
When the app restores from `GET /customer/trips/active`
Then the schema includes trip status, driver, vehicle type, payment method, and cash handshake state
```

---
task_id: SHAR-04
component: Driver Operational Contracts
priority: High
status: Todo
estimated_hours: 9
---
# SHAR-04 - Define Driver Status, Location, Dispatch, and Trip Schemas

## Description
Specify driver-facing contracts for profile setup, go-online guards, GPS updates, dispatch events, trip actions, breaks, active-trip restore, and informational earnings.

## Technical Specifications
- Cover `PUT /api/v1/driver/profile`, `POST /driver/status`, `PUT /driver/location`, `POST /driver/location/batch`, trip `arrived/start/complete/cancel`, `GET /driver/trips/active`, and `GET /driver/earnings`.
- Preserve `ERR_SUBSCRIPTION_EXPIRED`, `ERR_DRIVER_DOCS_PENDING`, `ERR_DRIVER_DOCS_EXPIRED`, `ERR_BACKGROUND_CHECK_INCOMPLETE`, `ERR_DRIVER_NOT_APPROVED`, `ERR_SUBSCRIPTION_LOCKED_PENDING_APPROVAL`, `ERR_BREAK_LIMIT_REACHED`, `ERR_CASH_HANDSHAKE_PENDING`.
- GPS payload supports `lat`, `lng`, `heading`, `speed`, `accuracy`, `timestamp`; batch cache max is 30 positions.
- Driver heartbeat and location contracts must support 60s liveness and 120s stale exclusion.
- Contract docs must state that 3s live GPS ticks update backend in-memory state for matching and map refresh, while durable SQLite writes occur on decisive driver status/trip changes or a 60s asynchronous batch flush.
- Active-trip driver contracts expose verified assigned-customer phone visibility for cellular system dialer handoff only; no VoIP/WebRTC signalling fields are allowed.

## Acceptance Criteria
```gherkin
Given a verified driver attempts to go online
When a guard fails
Then the typed response includes the exact shared error code needed by the driver UI
```

---
task_id: SHAR-05
component: Subscription Contracts
priority: High
status: Todo
estimated_hours: 8
---
# SHAR-05 - Define Subscription, Auto-Renew, and Exemption Schemas

## Description
Create shared contracts for driver subscriptions, provider checkout, cancellation, auto-renew, admin overrides, and exemptions.

## Technical Specifications
- Cover driver endpoints: `POST /driver/subscriptions/purchase`, `GET /driver/subscriptions/active`, `GET /driver/subscriptions`, `POST /driver/subscriptions/cancel`, `PUT /driver/subscriptions/auto-renew`.
- Cover admin endpoints: `GET /admin/drivers/:id/subscriptions`, `POST /admin/drivers/:id/subscriptions/override`, `/cancel`, `PUT /auto-renew`, and exemption CRUD.
- Plans: monthly 30d, quarterly 90d, semi_annual 180d, annual 365d; auto-renew charge 3 days before end; grace period 7 days.
- MyPay is the only checkout provider; responses include `token`, `payment_url`, `amount`, `currency`, `return_url`, `cancel_url`, and activation state.
- Auto-renew no-op returns `409 ERR_AUTO_RENEW_ALREADY_SET` when requested value already matches current state.

## Acceptance Criteria
```gherkin
Given a driver purchases a subscription
When the provider response is created
Then the shared response includes subscription id, MyPay token, payment_url, amount, currency, plan type, end date, and auto-renew status
```

---
task_id: SHAR-06
component: Vehicle Pricing Contracts
priority: High
status: Todo
estimated_hours: 7
---
# SHAR-06 - Define Vehicle Type and Gender Pricing Contracts

## Description
Standardize public and admin vehicle type schemas with dual gender rate cards and pricing invariants.

## Technical Specifications
- Cover `GET /api/v1/vehicle-types`, `GET /api/v1/admin/vehicle-types`, `POST/PATCH/DELETE /admin/vehicle-types`.
- `VehicleTypeInfo` includes `name_key`, localized display names, icon, `max_passengers`, `sort_order`, `is_active`, and two generated pricing cards: `male_rate_card` and `female_rate_card`.
- Each rate card includes `request_base_fare`, `distance_rate_per_km`, `time_rate_interval_minutes`, `time_rate_per_interval`, optional `minimum_fare`, and `surge_enabled`. `time_rate_per_interval` may be `0` so the fare is distance-only after the fixed request price.
- Admin creates the vehicle category once; the backend automatically creates separate male and female pricing cards on save. Both cards must be present before the type can be activated; all monetary values are Decimal strings in LYD for rider-facing fares.
- Default catalog: taxi, moto, cargo.

## Acceptance Criteria
```gherkin
Given an admin creates a vehicle type
When the shared schema validates the rate card
Then both male and female pricing fields are required and invalid gender pricing is rejected
```

---
task_id: SHAR-07
component: Cash Handshake
priority: High
status: Todo
estimated_hours: 8
---
# SHAR-07 - Define Cash Handshake and Dispute Contracts

## Description
Model the manual cash confirmation protocol, driver dispute creation, admin dispute actions, and customer payment-facing states.

## Technical Specifications
- Cover `POST /customer/trips/:id/payment/customer-answer`, `POST /driver/trips/:id/payment/driver-answer`, `POST /driver/trips/:id/dispute-payment`, admin dispute list/detail/assign/resolve/flag.
- Cover production-only Direct P2P Settlement Console read/action contracts for admin control rooms: active/pending/completed/disputed trip selection, payment evidence timeline, visibility audit, dispute SLA state, violation points, and subscription compensation actions. These contracts must not expose simulation/demo operations.
- Preserve `cash_handshake_driver_timeout_minutes` default 30 and `cash_handshake_dispute_timeout_hours` default 48.
- States: `pending_customer`, `pending_driver_confirmation`, `completed`, `customer_denied`, `driver_denied`, `conflict_disputed`, `disputed`; timeout opens dispute and never auto-confirms in driver favor.
- The direct-settlement protocol is two-step and human-confirmed: customer sees the final fare and answers "have you paid?", then driver sees the receipt prompt and answers "have you received the value?". If both confirm, payment completes. If either denies, or answers conflict, the payment becomes an open dispute and a support/admin investigation ticket is created.
- Trip payment methods are direct only: cash, direct bank/local transfer, or OnePay/direct transfer agreed between customer and driver. OnePay is not integrated as a platform payment provider and must not create provider tokens, callbacks, balances, escrow, or platform-held funds.
- There is no internal wallet, escrow, stored balance, customer top-up, card storage, commission deduction, or platform financial mediation for trip settlement. The app records claims, confirmations, and dispute evidence only. Trip commission is 0%.
- Driver receiving credentials become visible to the rider only after driver acceptance commits: driver full name, profile photo, vehicle summary, verified phone, IBAN/RIB, OnePay direct-transfer id, bank name, and branch. Before acceptance, these fields are absent, not merely masked.
- Rider-to-driver personal information sharing requires explicit per-trip consent. With consent, the driver may see rider full name, verified phone, profile photo if present, and identity verification status only. National ID number, ID document photos, KYC files, and raw personal documents are forbidden outside admin KYC/support contexts.
- Errors: `ERR_CASH_HANDSHAKE_INVALID_STATE`, `ERR_ALREADY_MARKED_PAID`, `ERR_PAYMENT_DENIED_OPENED_DISPUTE`, `ERR_DISPUTE_ALREADY_RESOLVED`.

## Acceptance Criteria
```gherkin
Given a completed cash trip
When the customer marks paid
Then the shared response moves payment to pending driver confirmation and exposes the driver timeout minutes
```

---
task_id: SHAR-08
component: Admin Contracts
priority: High
status: Todo
estimated_hours: 9
---
# SHAR-08 - Define Admin Analytics, Monitoring, and Override Contracts

## Description
Create schemas for admin analytics, settings, audit logs, H3 monitoring, geo-queue overrides, direct-payment disputes, KYC review, financial audit, and control panel actions.

## Technical Specifications
- Cover analytics endpoints: revenue, trips, drivers, direct-payment confirmations, surge, subscriptions, subscription-revenue, disputes, vehicle-types-usage.
- Cover settings `PATCH /admin/settings/:key`, audit grids, H3 monitor APIs, geo-queue force-offline and move-to-back, KYC approve/reject/final approval, financial audit/subscription compensation operations, support ticket operations, panic incident review, and promotional discount CRUD.
- Cover Direct P2P Settlement Console endpoints: selected trip console read, evidence timeline export, consent visibility audit, dispute SLA assignment/resolution, violation point adjustment, direct-payment restriction, and subscription-day compensation. Console contracts are production-only and must not include `simulate`, `demo`, `seed`, or fake state mutation operations.
- Cover manual customer-abuse controls and driver compensation operations: customer cash restriction/reactivation, cumulative cancellation abuse flags, manual subscription day credits, and full subscription exemptions for one or more months with mandatory financial reason.
- H3 matching queues use resolution 8; dashboard/surge aggregate visualization may use resolution 6 only.
- Include permission constants: `VIEW_ANALYTICS`, `EXPORT_REPORTS`, `MANAGE_CUSTOMERS`, `MANAGE_DRIVERS`, `VERIFY_DRIVERS`, `MANAGE_DISPUTES`, `MANAGE_VEHICLE_TYPES`, `MANAGE_EXEMPTIONS`, `MANAGE_PROMOTIONS`, `MANAGE_SUPPORT`, `MANAGE_EMERGENCIES`.

## Acceptance Criteria
```gherkin
Given an admin action schema
When a role lacks the required permission
Then the contract exposes `ERR_INSUFFICIENT_PERMISSIONS` and no mutating action shape is accepted
```

---
task_id: SHAR-09
component: WebSocket Schemas
priority: High
status: Todo
estimated_hours: 10
---
# SHAR-09 - Define WebSocket Event Schemas

## Description
Publish typed client-to-server and server-to-client WebSocket event schemas for customer, driver, and admin channels.

## Technical Specifications
- Client events: `dispatch.accept`, `dispatch.decline`, `driver.location`, `driver.heartbeat`, `driver.status`, `trip.cancel`.
- Server events: `dispatch.ride_request`, `dispatch.ride_expired`, `dispatch.trip_assigned`, `trip.status_changed`, `trip.cancelled`, `driver.matched`, `driver.location`, `driver.arrived`, `trip.eta`, `payment.awaiting_customer_answer`, `payment.awaiting_driver_confirmation`, `payment.confirmed`, `payment.disputed`, `driver.break_started`, `driver.break_timeout`, `driver.returned_from_break`, `driver.queue_demotion`, `driver.subscription_expired`, `driver.subscription_expiring_soon`, `driver.subscription_activated`, `driver.subscription_days_credited`, `driver.document_rejected`, `driver.document_reminder`, `driver.approved`, `driver.kyc_status_changed`, `driver.cell_transition`, `customer.cash_restricted`, `panic.activated`, `panic.resolved`, `support.ticket_created`, `support.ticket_updated`, `monitor.metrics`, `monitor.h3_cell_status`, `monitor.driver_heartbeat`, `monitor.alert_new`, `settings.changed`.
- Unknown message types are ignored; WebSocket rate limit is 60/min burst 90 with close code 4004.
- WebSocket schemas explicitly exclude `voip.*`, `webrtc.*`, SDP, ICE, TURN/STUN, and call-control events; voice calls are initiated only by client apps through the mobile system dialer using verified phone DTO fields.

## Acceptance Criteria
```gherkin
Given any WebSocket payload
When the shared event schema validates it
Then consumers receive a discriminated union keyed by exact `type`
```

---
task_id: SHAR-10
component: Validation and Errors
priority: High
status: Todo
estimated_hours: 8
---
# SHAR-10 - Implement Shared Validation Rules and Error Catalog

## Description
Centralize validation combinators and response error codes so backend and apps render identical guard failures.

## Technical Specifications
- Include validators for email, password, phone, geolocation, H3 15-hex cell id, H3 resolution 0-15, LYD monetary values, subscription duration, exemption date rules, document upload, go-online guard, cash handshake allowed, auto-renew toggle, pricing invariant, promo windows, support payloads, panic payloads, and MyPay callbacks.
- Preserve complete error catalog including `ERR_SUBSCRIPTION_EXPIRED`, `ERR_SUBSCRIPTION_LOCKED_PENDING_APPROVAL`, `ERR_DRIVER_NOT_APPROVED`, `ERR_DOCUMENT_REJECTED_LIMIT`, `ERR_INVALID_H3_CELL`, `ERR_GENDER_MISMATCH`, `ERR_NO_SAME_GENDER_DRIVER_AVAILABLE`, `ERR_OSRM_ROUTE_FAILED`, `ERR_S3_UPLOAD_FAILED`, `ERR_TRACKING_PRIVACY_GUARD`, `ERR_MYPAY_PAYMENT_FAILED`, `ERR_SMTP_CONFIGURATION_INVALID`, `ERR_PANIC_ALREADY_ACTIVE`, `ERR_SUPPORT_TICKET_INVALID_STATE`, `ERR_PROMO_OVERLAP`, `ERR_PAYMENT_DENIED_OPENED_DISPUTE`, and `ERR_CASH_DISABLED_FOR_CUSTOMER`.
- All errors include HTTP status, stable code, display-safe message, and optional field details.

## Acceptance Criteria
```gherkin
Given an invalid request
When validation fails
Then the response uses a shared stable error code and field-level details where applicable
```

---
task_id: SHAR-11
component: Shared DTO Types
priority: Medium
status: Todo
estimated_hours: 8
---
# SHAR-11 - Generate Shared DTOs for Core Public Models

## Description
Generate shared DTO definitions used by all apps and backend contract tests.

## Technical Specifications
- Include `GeoPoint`, `UUID`, `UserPublic`, `DriverPublic`, `VehicleTypeInfo`, `PaymentReceipt`, `SubscriptionInfo`, `MyPayCheckoutSession`, `MyPayPayment`, `PromotionDiscountInfo`, `SupportTicket`, `SupportMessage`, `PanicIncident`, `DisputeTicket`, `DisputeTicketDetail`, `DriverProfile`, `EarningsSummary`, `H3CellMetrics`, `MonitorAlert`, `SubscriptionOverrideRequest`.
- Money values must be Decimal-safe strings; rider display currency defaults to LYD.
- DTOs must not expose password hashes, raw provider secrets, encrypted setting values, chat encryption keys, or any WebRTC/VoIP credentials.
- Assigned-trip DTOs may expose only the verified counterparty phone number and display name needed for cellular calling after driver assignment.

## Acceptance Criteria
```gherkin
Given generated shared DTOs
When TypeScript and Rust compile against them
Then all apps consume the same contract names, fields, and value domains
```

---
task_id: SHAR-12
component: Contract Tests
priority: Medium
status: Todo
estimated_hours: 10
---
# SHAR-12 - Add Contract Traceability and Schema Tests

## Description
Create contract-test coverage that proves the shared library preserves the five source specifications without drift.

## Technical Specifications
- Validate JSON schemas for all REST endpoints and WebSocket events.
- Add snapshot or golden tests for enum wire values, FSM transitions, validation errors, and DTO field presence.
- Trace required invariants: `hysteresis`, `cash_handshake_driver_timeout_minutes`, `ERR_SUBSCRIPTION_EXPIRED`, `ERR_DOCUMENT_REJECTED_LIMIT`, `MyPay`, `AES-256-GCM`, `last_assigned_at`, `WAL`, `LYD`, `in_memory_location_state`, `cellular_only_calls`, `panic.activated`, `support.ticket_created`, `SMTP`.
- Cross-check source docs: `shared-libraries.md`, `backend.md`, `driver-app.md`, `client-app.md`, `dashboard.md`.

## Acceptance Criteria
```gherkin
Given a contract change
When contract tests run
Then breaking wire-shape, enum, validation, or invariant drift fails before implementation proceeds
```

---
task_id: SHAR-13
component: OpenAPI and WebSocket Canonical Specification
priority: High
status: Todo
estimated_hours: 12
---
# SHAR-13 - Produce the Build-Blocking API Specification

## Description
Turn the backlog contracts into a single canonical REST and WebSocket specification that backend, customer app, driver app, admin dashboard, tests, and mocks must consume without local reinterpretation.

## Technical Specifications
- Define OpenAPI paths for every `/api/v1` REST endpoint listed across auth, customer, driver, admin, webhook, public catalog, support, panic, promotions, MyPay, SMTP-facing admin settings, and health checks.
- Every operation must define operation id, auth requirement, permission bits where applicable, idempotency rule, request schema, success schema, error schema, pagination shape, and audit side effects.
- Define WebSocket client-to-server and server-to-client messages as discriminated unions keyed by exact `type`, with channel scope: customer, driver, admin, monitor, support, and panic.
- Mark every monetary value as a Decimal-safe string and every timestamp as ISO 8601 UTC unless explicitly documented as local display only.
- Document forbidden fields: wallet top-up, stored card data, VoIP/WebRTC signalling, raw secrets, password hashes, chat encryption keys, provider credentials, and unmasked encrypted settings.
- Generate contract fixtures from this specification before UI or backend code is written.

## Acceptance Criteria
```gherkin
Given a developer starts any backend or frontend task
When they need an endpoint, event, enum, DTO, or error code
Then the canonical specification already defines it without requiring invention inside implementation code
```

---
task_id: SHAR-14
component: State Machine Transition Matrix
priority: High
status: Todo
estimated_hours: 10
---
# SHAR-14 - Define Cross-Platform FSM Transition Tables

## Description
Create explicit transition tables for the platform states so backend enforcement, frontend reducers, WebSocket events, and tests all agree on legal and illegal transitions.

## Technical Specifications
- Define state matrices for trip lifecycle, dispatch offer lifecycle, cash handshake, direct payment confirmation, driver availability, break state, KYC review, subscription lifecycle, support ticket lifecycle, panic incident lifecycle, dispute lifecycle, and promotion lifecycle.
- Each transition must name the triggering actor, command/event, required preconditions, transaction boundary, emitted WebSocket event, audit record, timeout worker if any, and terminal-state behavior.
- Illegal transitions must map to stable error codes from SHAR-10.
- Reducer fixtures for customer, driver, and admin clients must be generated from these matrices so UI state cannot drift from backend authority.

## Acceptance Criteria
```gherkin
Given any command attempts to mutate platform state
When the current state and actor are known
Then the transition matrix determines whether the command is accepted, rejected, audited, and broadcast
```

---
task_id: SHAR-15
component: Planning Traceability Matrix
priority: Medium
status: Todo
estimated_hours: 8
---
# SHAR-15 - Map Every Feature to Contracts, Screens, Tables, Events, and Tests

## Description
Create a planning traceability matrix inside the shared contract workstream so no feature is implemented without its database, API, event, UI, permission, and test obligations.

## Technical Specifications
- For each backlog task, record linked DTOs, REST operations, WebSocket events, database tables, frontend routes/screens, RBAC permissions, settings keys, background workers, audit logs, and test scenarios.
- Mark each dependency as required before implementation, required before release, or optional after MVP.
- Include explicit MVP cut lines so customer booking, driver dispatch, admin monitoring, subscription, cash handshake, support, and panic can be staged without contradicting the final architecture.
- Trace external provider assumptions for MyPay, SMTP, S3-compatible storage, OSRM/Valhalla, and mobile geolocation permissions.

## Acceptance Criteria
```gherkin
Given a planning reviewer selects any backlog task
When they inspect the traceability matrix
Then they can see every contract, table, event, screen, permission, worker, and test needed to build it from scratch
```

## Canonical Planning Blueprint

This section is the planning lock for the shared contract workstream. Backend, customer app, driver app, dashboard, tests, mocks, and migrations must not invent fields, enum values, state names, operation ids, or error codes outside this blueprint. When implementation reveals a missing contract, the missing shape is added here first, then consumed downstream.

### Shared Specification Package

The canonical specification is generated as one package with these artifacts:

- `openapi.json`: REST paths, request schemas, response schemas, auth mode, permission requirement, pagination shape, idempotency rule, audit side effect, and stable operation id.
- `websocket-events.schema.json`: discriminated unions for inbound and outbound events keyed by exact `type`.
- `enums.schema.json`: lowercase snake_case wire values shared by Rust, TypeScript, SQLite CHECK constraints, and fixtures.
- `fsm-matrix.json`: legal and illegal transitions for trip, dispatch, cash handshake, direct payment confirmation, driver availability, break, KYC, subscription, support, panic, dispute, and promotion states.
- `errors.schema.json`: stable error catalog with HTTP status, display-safe message, field details shape, retryability, and operator visibility.
- `fixtures/`: golden REST, WebSocket, reducer, and database contract fixtures used by backend and frontend tests.

Generated Rust and TypeScript types must preserve Decimal-safe monetary strings, ISO 8601 UTC timestamps, UUID strings, and explicit nullable fields. Optional and nullable are not interchangeable: optional means omitted by role or projection; nullable means field is present with `null` as an intentional state.

### Canonical Enum Wire Values

| Enum | Values |
| --- | --- |
| `UserRole` | `customer`, `driver`, `analyst`, `support_agent`, `fleet_operator`, `admin`, `super_admin` |
| `Gender` | `male`, `female` |
| `TripStatus` | `requested`, `matching`, `driver_assigned`, `arrived`, `in_progress`, `completed`, `cancelled`, `rated` |
| `DispatchOfferStatus` | `pending`, `accepted`, `declined`, `timed_out`, `expired`, `cancelled`, `conflict` |
| `PaymentMethod` | `cash`, `local_transfer`, `onepay_direct`, `mypay_subscription` |
| `TripPaymentStatus` | `not_required`, `pending_customer`, `pending_driver_confirmation`, `completed`, `disputed`, `cancelled` |
| `CashHandshakeStatus` | `not_started`, `pending_customer`, `pending_driver_confirmation`, `confirmed`, `customer_denied`, `driver_denied`, `conflict_disputed`, `disputed` |
| `P2PSettlementConsoleStatus` | `not_available`, `active_trip`, `pending_customer`, `pending_driver_confirmation`, `confirmed`, `disputed`, `sla_review`, `resolved` |
| `DriverStatus` | `offline`, `going_online`, `online_idle`, `dispatch_pending`, `assigned`, `arrived`, `in_progress`, `on_break`, `suspended` |
| `DriverStatusReason` | `manual`, `subscription_expired`, `docs_pending`, `docs_expired`, `background_check_incomplete`, `cash_handshake_pending`, `admin_force_offline`, `break_timeout`, `rejection_penalty`, `gps_stale`, `panic_active` |
| `DriverBreakType` | `prayer`, `rest`, `fuel_stop` |
| `SubscriptionPlan` | `monthly`, `quarterly`, `semi_annual`, `annual` |
| `SubscriptionStatus` | `pending_payment`, `active`, `grace_period`, `expired`, `cancelled`, `refunded`, `overridden` |
| `ExemptionType` | `full`, `partial` |
| `ExemptionReasonType` | `admin_override`, `promotion`, `financial_hardship`, `technical_issue`, `partner_driver` |
| `RegistrationStatus` | `profile_pending`, `documents_pending`, `under_review`, `reupload_required`, `approved`, `rejected`, `expired` |
| `DocType` | `license_front`, `license_back`, `vehicle_registration`, `insurance`, `profile_photo`, `id_front`, `id_back`, `selfie`, `background_check` |
| `CheckStatus` | `not_started`, `pending`, `passed`, `flagged`, `failed`, `expired` |
| `VerificationStatus` | `pending`, `approved`, `rejected`, `expired` |
| `DisputeReason` | `customer_claimed_unpaid`, `amount_mismatch`, `wrong_trip`, `fraud_suspected`, `other` |
| `DisputeStatus` | `open`, `assigned`, `waiting_customer`, `waiting_driver`, `resolved_driver_favor`, `resolved_customer_favor`, `dismissed`, `closed` |
| `SupportTicketStatus` | `open`, `assigned`, `waiting_requester`, `waiting_internal`, `resolved`, `closed`, `reopened` |
| `PanicIncidentStatus` | `active`, `acknowledged`, `escalated`, `resolved`, `false_alarm` |
| `PromotionStatus` | `draft`, `scheduled`, `active`, `expired`, `disabled` |
| `PaymentProvider` | `none`, `mypay` |
| `ActorType` | `customer`, `driver`, `admin`, `system`, `provider` |
| `ValueType` | `string`, `integer`, `decimal`, `boolean`, `json`, `secret`, `duration_minutes` |

`PaymentMethod.mypay_subscription` is reserved only for provider-side driver subscription purchase records and must never appear as a customer trip payment method. Trip settlement supports only direct `cash`, `local_transfer`, and `onepay_direct`; OnePay is documented as user-to-user direct transfer, not a platform-integrated PSP. Card, wallet, top-up, stored card, escrow, commission deduction, and in-app balance values are forbidden.

### Core DTO Registry

| DTO | Required fields | Forbidden fields |
| --- | --- | --- |
| `GeoPoint` | `lat`, `lng`, `accuracy_meters`, `timestamp_utc` | raw device id |
| `UserPublic` | `id`, `role`, optional `full_name`, `gender`, `phone_verified`, `created_at` | password hash, token version |
| `DriverPublic` | `id`, `display_name`, `gender`, `age`, `rating`, `vehicle_type`, `verified_phone`, `backup_phone_available`, `profile_photo_url` | exact home address, document URLs |
| `VehicleTypeInfo` | `id`, `name_key`, `name_en`, `name_ar`, `icon`, `max_passengers`, `sort_order`, `is_active`, gender rate card Decimal strings | float money |
| `FareBreakdown` | `currency`, `base_fare`, `distance_fare`, `time_fare`, `surge_amount`, `promotion_discount`, `booking_fee`, `cancellation_fee`, `total_before_discount`, `total_due`, `commission_rate=0` | non-zero commission line |
| `TripSummary` | `id`, `status`, `payment_status`, `cash_handshake_status`, `pickup`, `dropoff`, `vehicle_type`, `fare`, `created_at` | chat keys, provider secrets |
| `ActiveTripCustomer` | `trip`, `assigned_driver`, `route_encoded`, `eta_seconds`, `driver_phone_visible`, `panic_incident` | driver private docs |
| `ActiveTripDriver` | `trip`, `customer_public`, `route_encoded`, `pickup_geofence`, `dropoff_geofence`, `customer_phone_visible`, `payment_action` | customer admin flags |
| `DriverDirectPaymentCredentials` | `driver_id`, `display_name`, `profile_photo_url`, `verified_phone`, `vehicle_summary`, `iban_or_rib`, `onepay_direct_id`, `bank_name`, `bank_branch`, `visible_after_acceptance_at` | provider tokens, bank login data, private documents |
| `RiderSharedVerificationInfo` | `rider_id`, `full_name`, `verified_phone`, `profile_photo_url`, `identity_verification_status`, `consented_at`, `expires_at` | national id number, ID photos, KYC document URLs |
| `DirectP2PSettlementConsole` | `trip`, `payment`, `driver_credentials_visibility`, `rider_consent_state`, `evidence_timeline`, `dispute_sla`, `violation_points`, `allowed_admin_actions`, `forbidden_admin_actions` | simulate/demo commands, wallet operations, transfer/refund actions |
| `MyPayCheckoutSession` | `subscription_id`, `token`, `payment_url`, `amount`, `currency`, `return_url`, `cancel_url`, `expires_at` | merchant secret, card data |
| `SupportTicket` | `id`, `requester_type`, `subject`, `status`, `priority`, `linked_trip_id`, `linked_panic_id`, `created_at`, `updated_at` | internal notes in requester projection |
| `PanicIncident` | `id`, `actor_type`, `trip_id`, `status`, `latest_location`, `severity`, `created_at`, `resolved_at` | responder private contact data |
| `DisputeTicketDetail` | `id`, `trip_id`, `payment_id`, `status`, `reason`, `amount`, `evidence_summary`, `resolution`, `audit_timeline` | unrestricted chat transcript |
| `H3CellMetrics` | `h3_cell_6`, `driver_count`, `idle_count`, `stale_count`, `active_panic_count`, `updated_at` | resolution 8 queue internals unless admin drilldown |

Every API response uses `{ "data": ... }` for success and `{ "error": { "code", "message", "fields", "retryable", "request_id" } }` for failure. List responses use `{ "data": [], "page": { "cursor", "next_cursor", "limit", "total_estimate" } }`.

### REST Operation Registry

| Operation id | Method and path | Auth | Permission | Idempotency |
| --- | --- | --- | --- | --- |
| `auth.registerCustomer` | `POST /api/v1/auth/register` | public | none | email+phone unique |
| `auth.registerDriver` | `POST /api/v1/auth/register/driver` | public | none | email+phone unique |
| `auth.login` | `POST /api/v1/auth/login` | public | none | not idempotent; token version checked |
| `auth.refresh` | `POST /api/v1/auth/refresh` | refresh token | none | refresh token id |
| `catalog.listVehicleTypes` | `GET /api/v1/vehicle-types` | optional | none | safe read |
| `customer.estimateTrip` | `POST /api/v1/customer/estimate` | customer | none | stateless quote |
| `customer.createTrip` | `POST /api/v1/customer/trips` | customer | none | `Idempotency-Key` required |
| `customer.getActiveTrip` | `GET /api/v1/customer/trips/active` | customer | none | safe read |
| `customer.cancelTrip` | `POST /api/v1/customer/trips/{trip_id}/cancel` | customer | none | trip state conditional |
| `customer.answerPaymentMade` | `POST /api/v1/customer/trips/{trip_id}/payment/customer-answer` | customer | none | payment state conditional |
| `customer.rateTrip` | `POST /api/v1/customer/trips/{trip_id}/rate` | customer | none | one rating per actor |
| `customer.createPanic` | `POST /api/v1/customer/trips/{trip_id}/panic` | customer | none | one active incident per trip+actor |
| `driver.updateProfile` | `PUT /api/v1/driver/profile` | driver | none | profile version |
| `driver.requestUploadUrl` | `POST /api/v1/driver/documents/upload-url` | driver | none | document type+upload nonce |
| `driver.confirmDocumentUpload` | `POST /api/v1/driver/documents/confirm` | driver | none | object key unique |
| `driver.setStatus` | `POST /api/v1/driver/status` | driver | none | status transition conditional |
| `driver.putLocation` | `PUT /api/v1/driver/location` | driver | none | latest timestamp wins |
| `driver.batchLocation` | `POST /api/v1/driver/location/batch` | driver | none | position timestamp dedupe |
| `driver.getActiveTrip` | `GET /api/v1/driver/trips/active` | driver | none | safe read |
| `driver.acceptDispatch` | WebSocket `dispatch.accept` | driver | none | dispatch offer conditional |
| `driver.declineDispatch` | WebSocket `dispatch.decline` | driver | none | dispatch offer conditional |
| `driver.arriveTrip` | `POST /api/v1/driver/trips/{trip_id}/arrive` | driver | none | trip state conditional |
| `driver.startTrip` | `POST /api/v1/driver/trips/{trip_id}/start` | driver | none | trip state conditional |
| `driver.completeTrip` | `POST /api/v1/driver/trips/{trip_id}/complete` | driver | none | trip state conditional |
| `driver.answerPaymentReceived` | `POST /api/v1/driver/trips/{trip_id}/payment/driver-answer` | driver | none | payment state conditional |
| `driver.disputePayment` | `POST /api/v1/driver/trips/{trip_id}/dispute-payment` | driver | none | one active dispute |
| `driver.purchaseSubscription` | `POST /api/v1/driver/subscriptions/purchase` | driver | none | pending subscription token |
| `support.createTicket` | `POST /api/v1/support/tickets` | authenticated | none | `Idempotency-Key` recommended |
| `support.replyTicket` | `POST /api/v1/support/tickets/{ticket_id}/messages` | authenticated | none | message client id |
| `admin.analyticsRevenue` | `GET /api/v1/admin/analytics/revenue` | admin | `VIEW_ANALYTICS` | safe read |
| `admin.patchSetting` | `PATCH /api/v1/admin/settings/{key}` | admin | `MANAGE_SETTINGS` | setting version |
| `admin.finalApproveDriver` | `POST /api/v1/admin/drivers/{driver_id}/kyc/final-approval` | admin | `VERIFY_DRIVERS` | driver status conditional |
| `admin.resolveDispute` | `POST /api/v1/admin/disputes/{dispute_id}/resolve` | admin | `MANAGE_DISPUTES` | dispute status conditional |
| `admin.getDirectP2PSettlementConsole` | `GET /api/v1/admin/trips/{trip_id}/direct-p2p-console` | admin | `MANAGE_DISPUTES` or `MANAGE_SUPPORT` | safe read |
| `admin.assignDirectP2PDispute` | `POST /api/v1/admin/direct-p2p-disputes/{dispute_id}/assign` | admin | `MANAGE_DISPUTES` | dispute assignment conditional |
| `admin.resolveDirectP2PDispute` | `POST /api/v1/admin/direct-p2p-disputes/{dispute_id}/resolve` | admin | `MANAGE_DISPUTES` | dispute terminal transition |
| `admin.adjustDirectP2PViolationPoints` | `POST /api/v1/admin/users/{user_id}/direct-p2p-violation-points` | admin | `MANAGE_DISPUTES` | immutable audit row |
| `admin.restrictCustomerCash` | `POST /api/v1/admin/customers/{customer_id}/cash-restriction` | admin | `MANAGE_CUSTOMERS` | customer status conditional |
| `admin.creditDriverSubscriptionDays` | `POST /api/v1/admin/drivers/{driver_id}/subscription-day-credit` | admin | `MANAGE_EXEMPTIONS` | credit reason and active subscription |
| `admin.grantDriverSubscriptionExemption` | `POST /api/v1/admin/drivers/{driver_id}/subscription-exemptions` | admin | `MANAGE_EXEMPTIONS` | no overlapping active exemption |
| `admin.moveDriverToBack` | `POST /api/v1/admin/h3-cells/{h3_cell_8}/drivers/{driver_id}/move-to-back` | admin | `MANAGE_DRIVERS` | queue marker update |
| `webhook.mypay` | `POST /api/v1/webhooks/mypay` | HMAC | none | provider transaction id |
| `health.readiness` | `GET /api/v1/health/ready` | internal/public by env | none | safe read |

### WebSocket Event Registry

Inbound client events are restricted to `dispatch.accept`, `dispatch.decline`, `driver.location`, `driver.heartbeat`, `driver.status`, `trip.cancel`, and `support.typing`. Every inbound event carries `type`, `event_id`, `sent_at`, and a payload object. Unknown inbound types are ignored and counted; malformed known types return `ERR_WS_INVALID_PAYLOAD`; repeated abuse closes with code `4004`.

Outbound events include `dispatch.ride_request`, `dispatch.ride_expired`, `dispatch.trip_assigned`, `trip.status_changed`, `trip.cancelled`, `driver.matched`, `driver.location`, `driver.arrived`, `trip.eta`, `payment.awaiting_customer_answer`, `payment.awaiting_driver_confirmation`, `payment.confirmed`, `payment.disputed`, `direct_p2p.driver_credentials_visible`, `direct_p2p.rider_info_consent_changed`, `direct_p2p.console_updated`, `direct_p2p.violation_points_changed`, `driver.break_started`, `driver.break_timeout`, `driver.returned_from_break`, `driver.queue_demotion`, `driver.subscription_expired`, `driver.subscription_expiring_soon`, `driver.subscription_activated`, `driver.subscription_days_credited`, `driver.document_rejected`, `driver.document_reminder`, `driver.approved`, `driver.kyc_status_changed`, `driver.cell_transition`, `customer.cash_restricted`, `panic.activated`, `panic.resolved`, `support.ticket_created`, `support.ticket_updated`, `monitor.metrics`, `monitor.h3_cell_status`, `monitor.driver_heartbeat`, `monitor.alert_new`, and `settings.changed`.

No event namespace may begin with `voip.` or `webrtc.`. SDP, ICE, TURN/STUN, call-control, call recording, replay, and call metadata are forbidden payloads. Assigned-trip DTOs may expose only verified phone numbers for system dialer handoff.

### FSM Transition Tables

Trip lifecycle:

| From | Command/event | Actor | Preconditions | To | Error if invalid | Event |
| --- | --- | --- | --- | --- | --- | --- |
| `requested` | create trip accepted | backend | valid estimate snapshot, no active trip | `matching` | `ERR_TRIP_ALREADY_ACTIVE` | `trip.status_changed` |
| `matching` | dispatch accepted | driver/backend | offer pending, driver eligible | `driver_assigned` | `ERR_DISPATCH_CONFLICT` | `dispatch.trip_assigned` |
| `matching` | cancel | customer/backend | no accepted offer committed | `cancelled` | `ERR_TRIP_CANCEL_CONFLICT` | `trip.cancelled` |
| `driver_assigned` | arrive | driver | within pickup geofence or soft override logged | `arrived` | `ERR_GEOFENCE_REQUIRED` | `driver.arrived` |
| `arrived` | start | driver | anti-fraud hold elapsed | `in_progress` | `ERR_TRIP_INVALID_STATE` | `trip.status_changed` |
| `in_progress` | complete | driver | dropoff geofence or recalculation reason | `completed` | `ERR_TRIP_INVALID_STATE` | `trip.status_changed` |
| `completed` | payment confirmed | driver/system | direct cash/local-transfer/OnePay confirmation complete | `completed` | `ERR_CASH_HANDSHAKE_INVALID_STATE` | `payment.confirmed` |
| `completed` | rating complete or auto-close | customer/driver/system | payment terminal | `rated` | `ERR_RATING_INVALID_STATE` | `trip.status_changed` |

Cash handshake:

| From | Command/event | Actor | Preconditions | To | Timeout |
| --- | --- | --- | --- | --- | --- |
| `not_started` | trip completed with cash/local_transfer | backend | trip status completed | `pending_customer` | none |
| `pending_customer` | customer answers paid=yes | customer | fare displayed and payment method cash/local_transfer/onepay_direct | `pending_driver_confirmation` | driver response timer only for escalation visibility |
| `pending_customer` | customer answers paid=no | customer | fare displayed | `customer_denied` then `disputed` | support/admin ticket opens immediately |
| `pending_driver_confirmation` | driver answers received=yes | driver | customer claimed paid | `confirmed` | trip closes successfully |
| `pending_driver_confirmation` | driver answers received=no | driver | customer claimed paid | `driver_denied` then `disputed` | support/admin ticket opens immediately |
| `pending_driver_confirmation` | timeout | system | no driver answer | `conflict_disputed` then `disputed` | support/admin ticket opens; no auto-confirm |

Driver availability:

| From | Command/event | Actor | Preconditions | To | Side effect |
| --- | --- | --- | --- | --- | --- |
| `offline` | go online | driver | verified, active subscription/exemption, no suspension, fresh docs | `online_idle` | enters H3 queue |
| `online_idle` | ride request | backend | live/stale threshold acceptable | `dispatch_pending` | dispatch offer starts |
| `dispatch_pending` | accept | driver | offer pending | `assigned` | removed from idle queue |
| `dispatch_pending` | decline/timeout | driver/system | offer pending | `online_idle` | rejection counter updates |
| `online_idle` | start break | driver | break limit available | `on_break` | queue position frozen |
| `on_break` | timeout | system | break duration exceeded | `online_idle` | move to back |
| any non-trip state | force offline | admin/system | audited reason | `offline` | queue exit |

Subscription:

| From | Trigger | To | Rule |
| --- | --- | --- | --- |
| `approved` driver with no active plan | purchase requested | `pending_payment` | MyPay checkout token stored; unapproved drivers receive `ERR_SUBSCRIPTION_LOCKED_PENDING_APPROVAL` |
| `pending_payment` | verified webhook success | `active` | redirect alone never activates |
| `active` | auto-renew failure inside grace | `grace_period` | online guard still passes until grace end |
| `grace_period` | grace end | `expired` | next go-online blocks |
| `active` | admin override | `overridden` | audit financial impact |
| any active-like | admin cancel | `cancelled` | subscription cancellation policy recorded where applicable; trip-fare refunds are not available because trip settlement is direct |

Support, panic, dispute, KYC, and promotion FSMs follow the same matrix format and must be represented in `fsm-matrix.json` before code is generated. Illegal transitions always map to a stable `ERR_*` code rather than free-form text.

### Error Catalog Lock

All errors carry `http_status`, `code`, `message`, `fields`, `retryable`, and `request_id`. Required initial catalog:

| Code | HTTP | Retryable | Used by |
| --- | --- | --- | --- |
| `ERR_VALIDATION_FAILED` | 422 | false | all request validators |
| `ERR_AUTH_EMAIL_EXISTS` | 409 | false | registration |
| `ERR_AUTH_PHONE_EXISTS` | 409 | false | registration |
| `ERR_AUTH_INVALID_CREDENTIALS` | 401 | false | login |
| `ERR_AUTH_RATE_LIMITED` | 429 | true | auth throttles |
| `ERR_INSUFFICIENT_PERMISSIONS` | 403 | false | admin RBAC |
| `ERR_TRIP_ALREADY_ACTIVE` | 409 | false | customer booking |
| `ERR_TRIP_TOO_SHORT` | 422 | false | estimate/create trip |
| `ERR_TRIP_INVALID_STATE` | 409 | false | trip actions |
| `ERR_DISPATCH_CONFLICT` | 409 | true | dispatch accept race |
| `ERR_TRACKING_PRIVACY_GUARD` | 403 | false | customer location relay |
| `ERR_SUBSCRIPTION_EXPIRED` | 402 | false | driver go-online guard |
| `ERR_AUTO_RENEW_ALREADY_SET` | 409 | false | subscription auto-renew |
| `ERR_EXEMPTION_ALREADY_ACTIVE` | 409 | false | admin exemptions |
| `ERR_DRIVER_DOCS_PENDING` | 403 | false | go-online guard |
| `ERR_DRIVER_DOCS_EXPIRED` | 403 | false | go-online guard |
| `ERR_BACKGROUND_CHECK_INCOMPLETE` | 403 | false | KYC guard |
| `ERR_DRIVER_NOT_APPROVED` | 403 | false | driver subscription and go-online guard |
| `ERR_SUBSCRIPTION_LOCKED_PENDING_APPROVAL` | 403 | false | driver subscription checkout |
| `ERR_DOCUMENT_REJECTED_LIMIT` | 409 | false | KYC |
| `ERR_INVALID_H3_CELL` | 422 | false | H3 APIs |
| `ERR_GENDER_MISMATCH` | 409 | false | gender-segregated matching |
| `ERR_NO_SAME_GENDER_DRIVER_AVAILABLE` | 404 | true | matching |
| `ERR_OSRM_ROUTE_FAILED` | 502 | true | route service |
| `ERR_S3_UPLOAD_FAILED` | 502 | true | document upload |
| `ERR_CASH_HANDSHAKE_INVALID_STATE` | 409 | false | payment |
| `ERR_ALREADY_MARKED_PAID` | 409 | false | customer payment |
| `ERR_PAYMENT_DENIED_OPENED_DISPUTE` | 409 | false | cash/local-transfer payment |
| `ERR_DISPUTE_ALREADY_RESOLVED` | 409 | false | dispute admin |
| `ERR_CASH_DISABLED_FOR_CUSTOMER` | 403 | false | customer booking/payment method guard |
| `ERR_MYPAY_PAYMENT_FAILED` | 502 | true | MyPay integration |
| `ERR_SMTP_CONFIGURATION_INVALID` | 422 | false | settings/email |
| `ERR_PANIC_ALREADY_ACTIVE` | 409 | false | panic |
| `ERR_SUPPORT_TICKET_INVALID_STATE` | 409 | false | support |
| `ERR_PROMO_OVERLAP` | 409 | false | promotions |
| `ERR_WS_INVALID_PAYLOAD` | 400 | false | WebSocket |

### Traceability Matrix

| Feature slice | Contracts | Tables | Screens | Events | Tests | MVP |
| --- | --- | --- | --- | --- | --- | --- |
| Auth | `auth.*`, `UserPublic`, auth errors | `users`, `refresh_tokens`, `auth_audit_log` | customer auth, driver auth, admin login | none | unit, contract, E2E auth smoke | yes |
| Vehicle catalog and pricing | `catalog.listVehicleTypes`, `customer.estimateTrip`, `VehicleTypeInfo`, `FareBreakdown` | `vehicle_types`, `promotional_discounts`, `setting_audit_log` | customer booking, admin vehicle types | `settings.changed` | unit, contract, pricing golden | yes |
| Customer booking | `customer.estimateTrip`, `customer.createTrip`, `customer.cancelTrip` | `trips`, `payments`, `trip_events` | booking, matching, assigned, arrived, in progress | `trip.status_changed`, `driver.matched`, `trip.eta` | reducer, integration, E2E | yes |
| Driver dispatch | `driver.setStatus`, dispatch WS, trip actions | `drivers`, `driver_queue_markers`, `dispatch_offers`, `location_snapshots` | online map, dispatch modal, trip HUD | `dispatch.ride_request`, `dispatch.trip_assigned`, `driver.queue_demotion` | concurrency, reducer, E2E | yes |
| Direct payment confirmation | `customer.answerPaymentMade`, `driver.answerPaymentReceived`, `driver.disputePayment` | `payments`, `dispute_tickets`, `financial_audit`, `support_tickets` | customer payment, driver payment, admin disputes | `payment.awaiting_customer_answer`, `payment.awaiting_driver_confirmation`, `payment.confirmed`, `payment.disputed` | integration, worker, contract | yes |
| Subscription | `driver.purchaseSubscription`, admin subscription APIs, webhook MyPay | `driver_subscriptions`, `subscription_exemptions`, `mypay_transactions` | driver subscription, admin subscriptions | `driver.subscription_activated`, `driver.subscription_expired` | webhook, idempotency, E2E | yes |
| KYC | document upload and admin review APIs | `driver_documents`, `driver_background_checks`, `kyc_audit_log` | driver onboarding, admin KYC | `driver.document_rejected`, `driver.approved` | upload, contract, admin flow | yes |
| Support | support ticket APIs | `support_tickets`, `support_messages`, `support_audit_log` | support centers, admin support | `support.ticket_created`, `support.ticket_updated` | integration, RBAC, E2E | yes |
| Panic | panic APIs and admin incident review | `panic_incidents`, `panic_audit_log` | active trip panic, admin emergency | `panic.activated`, `panic.resolved` | integration, E2E safety | yes |
| Monitoring | admin analytics and H3 monitor APIs | read models over trips/drivers/payments, `monitor_alerts` | dashboard overview, H3 monitor | `monitor.metrics`, `monitor.h3_cell_status` | contract, dashboard flow | yes |
| Ops | health, backup, provider runbooks | `email_queue`, `email_delivery_log`, backup manifests | admin settings, ops runbooks | `settings.changed` | operational verification | yes |

The MVP cut is intentionally broad enough to build a working marketplace loop: auth, vehicle catalog, customer booking, driver online/dispatch/trip, cash/local-transfer handshake, admin monitoring, settings, MyPay driver subscription, support, panic, backups, and CI gates. Wallets, stored cards, VoIP/WebRTC, advanced loyalty, and non-essential admin analytics are outside MVP and must remain absent from generated contracts.
