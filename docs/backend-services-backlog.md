---
task_id: BACK-01
component: Backend Architecture
priority: High
status: Todo
estimated_hours: 10
---
# BACK-01 - Build Loco.rs Modular Backend Foundation

## Description
Set up the Rust backend as a modular monolith with bounded API modules and shared infrastructure.
## Technical Specifications
- Use Loco.rs, Axum handlers, SeaORM repositories, SQLite WAL, `rust_decimal`, JWT middleware, and `BackgroundAsync`.
- Modules: `api_admin`, `api_driver`, `api_customer`, `api_webhook`, `api_public`; services own business rules; infrastructure owns auth, settings cache, WebSocket sessions, S3 client, H3, OSRM.
- Public endpoints only for auth/register/login and vehicle catalog/estimates where specified; all other endpoints require JWT.
- No per-trip commission logic; revenue model is driver subscription plus platform fees.

## Acceptance Criteria
```gherkin
Given the backend boots
When routes are registered
Then customer, driver, admin, webhook, and public modules are independently addressable with shared middleware
```

---
task_id: BACK-02
component: Database Schema
priority: High
status: Todo
estimated_hours: 18
---
# BACK-02 - Implement SeaORM Entities and Reversible Migrations

## Description
Create code-defined SQLite schema for identity, operations, payments, subscriptions, documents, disputes, settings, monitoring, and audits.
## Technical Specifications
- Entities: `User`, `Driver`, `DriverSubscription`, `SubscriptionExemption`, `VehicleType`, `Trip`, `Payment`, `DriverDocument`, `Notification`, `DisputeTicket`, `PromotionalDiscount`, `SystemSettings`, `SettingAuditLog`.
- Add dashboard-required audit/support tables: `financial_audit`, `rating_adjustment_log`, `driver_warnings`, `chat_session`, `chat_message`, `chat_audit_access`, `support_tickets`, `support_messages`, `panic_incidents`, `email_queue`, `email_delivery_log`, and break/location logs where services require history.
- Enforce FK, UNIQUE, CHECK, immutable audit tables, one active subscription/exemption where applicable, and Decimal monetary storage.
- Generated SeaORM entity files are never hand-edited after generation.

## Acceptance Criteria
```gherkin
Given migrations run on an empty SQLite database
When SeaORM entities are generated
Then schema constraints match the source specifications and all migrations are reversible
```

---
task_id: BACK-03
component: Auth and RBAC
priority: High
status: Todo
estimated_hours: 14
---
# BACK-03 - Implement JWT Auth, Argon2id Passwords, and Admin RBAC

## Description
Build secure authentication, token lifecycle, role checks, and granular admin permissions.
## Technical Specifications
- Use Argon2id password hashing; JWT claims include user id, role, gender, token version, issue/expiry times.
- `require_auth` validates JWT, active account, token version, and revocation/logout state.
- Admin control uses `RequireRole<ROLE>` plus permission checks for `VIEW_ANALYTICS`, `EXPORT_REPORTS`, `MANAGE_CUSTOMERS`, `MANAGE_DRIVERS`, `VERIFY_DRIVERS`, `MANAGE_SETTINGS`, `MANAGE_DISPUTES`, `MANAGE_VEHICLE_TYPES`, `MANAGE_EXEMPTIONS`, `MANAGE_PROMOTIONS`, `MANAGE_SUPPORT`, `MANAGE_EMERGENCIES`.
- Rate limits: login 5/min, register 3/hour, password reset 2/hour, authenticated 100/min, admin 200/min.

## Acceptance Criteria
```gherkin
Given a revoked or stale JWT
When it is used on an authenticated endpoint
Then the backend returns the correct 401 shared auth error and performs no action
```

---
task_id: BACK-04
component: Settings and WAL
priority: High
status: Todo
estimated_hours: 12
---
# BACK-04 - Implement Dynamic Settings, Audit Trail, and SQLite WAL Discipline
## Description
Create runtime configuration storage with audit logging and concurrency rules suitable for SQLite WAL.
## Technical Specifications
- `system_settings` stores typed JSON values, min/max, encrypted secrets, SMTP fields, and admin metadata; encrypted values use AES-256-GCM at rest.
- `settings_audit_log` is append-only and records key, old/new value, actor, reason, timestamp; broadcast `settings.changed`.
- WAL mode supports single writer/multiple readers; simple reads target <50ms, single writes <100ms, multi-table write transactions <200ms, subscription/payment/dispute transactions <200ms.
- High-frequency driver location reads/writes never hit SQLite directly every 3s; active driver coordinates, speed, heading, heartbeat freshness, and H3 queue membership live in shared in-memory state for matching and map refresh.
- Persist driver location snapshots only on decisive status changes such as break start, trip accept, manual offline/online, trip lifecycle transitions, or an asynchronous batched flush scheduled every 60s.
- Cache settings in memory with TTL; never hardcode values such as break durations, hysteresis thresholds, fees, or subscription prices.
## Acceptance Criteria
```gherkin
Given an admin updates a valid setting
When the transaction commits
Then the new value is cached, an immutable audit row exists, and `settings.changed` is broadcast
```

---
task_id: BACK-05
component: Subscription
priority: High
status: Todo
estimated_hours: 18
---
# BACK-05 - Implement Driver Subscription, Auto-Renew, and Exemption Services

## Description
Build paid subscription and admin exemption logic that gates driver access without per-trip commission.
## Technical Specifications
- Plans: monthly 30d $49.99, quarterly 90d $129.99, semi_annual 180d $239.99, annual 365d $429.99; prices configurable.
- MyPay creates the hosted payment link, returns a `token` and `payment_url`, and activates the subscription only after a verified webhook callback.
- Auto-renew attempts 3 days before end; success extends, failure transitions to expired/pending with `grace_period_end = end_date + 7 days`.
- Exemptions may be full or partial; no overlapping active exemption; partial default discount 50%; admin override may start today or earlier by rule.

## Acceptance Criteria
```gherkin
Given a driver has no active subscription but has an active exemption
When the driver attempts to go online
Then the subscription guard passes and the driver can enter the geo-queue
```

---
task_id: BACK-06
component: Vehicle Pricing
priority: High
status: Todo
estimated_hours: 12
---
# BACK-06 - Implement Vehicle Types and Gender-Aware Fare Calculation

## Description
Create public/admin vehicle type APIs and server-authoritative fare calculation using dual gender rate cards.
## Technical Specifications
- Vehicle type catalog includes taxi, moto, cargo defaults; admin creates one vehicle category with max passenger capacity and localized display data, then the backend automatically creates separate male and female pricing cards for that category.
- Each pricing card stores `request_base_fare`, `distance_rate_per_km`, `time_rate_interval_minutes`, `time_rate_per_interval`, optional `minimum_fare`, and surge flag. `time_rate_per_interval` may be zero so calculation uses fixed request price plus distance only.
- Fare formula: request_base_fare + distance_rate_per_km * km + time_rate_per_interval * ceil(minutes / interval), minimum applied when configured, surge only when enabled; promotional discounts are applied before the minimum check; use `rust_decimal`, never float.
- Lock vehicle type, gender, route distance, and surge multiplier at booking; in-progress trips are unaffected by later admin price changes.
- Enforce `base_fare_female >= base_fare_male`; deactivation is soft and blocked if active trips reference the type.

## Acceptance Criteria
```gherkin
Given an admin changes taxi male distance rate
When a new male estimate is requested
Then the new estimate uses the updated rate and existing trips keep their original pricing snapshot
```

---
task_id: BACK-07
component: Geo-Queue
priority: High
status: Todo
estimated_hours: 22
---
# BACK-07 - Implement H3 Resolution 8 Geo-Queue Matching

## Description
Build fair driver matching with H3 cell queues, FIFO ordering, hysteresis, rejection penalties, and concurrency safety.
## Technical Specifications
- Compute `Driver.h3_cell_8` and `Trip.h3_pickup_cell_8` with H3 resolution 8; queue order is `last_assigned_at ASC` within the same gender partition.
- Enforce strict gender matching in the dispatch query: female customer trips can only select female drivers and male customer trips can only select male drivers. If no same-gender candidate exists after ring expansion, return the no-driver path with `ERR_NO_SAME_GENDER_DRIVER_AVAILABLE` rather than crossing genders.
- Maintain active driver ephemeral state in memory: latest `GeoPoint`, speed, heading, accuracy, heartbeat timestamp, current H3 cell, candidate ring, and pending H3 transition queue.
- Hysteresis defaults: `hysteresis_consecutive_readings=5`, `hysteresis_min_distance_meters=100`, `hysteresis_min_dwell_seconds=60`; confirmed cell change sets `last_assigned_at = NOW()`.
- Preserve rules: assignment/trip completion/manual offline-online move to back; breaks freeze position; break timeout and 3-rejection penalty move to back.
- Atomic matching prevents duplicate drivers for simultaneous trips; ring expansion and `driver_accept_timeout` default 30s drive dispatch attempts.
- Driver dispatch payload hides fare and price fields until the driver accepts. Before acceptance it may show pickup, dropoff, route direction/destination, distance/ETA, vehicle type, and customer gender only. After acceptance the backend sends the accepted-trip fare snapshot to the driver.
- SQLite stores durable queue markers and audit facts, not every live GPS tick; in-memory state is rebuilt from active drivers and latest durable snapshots on startup.

## Acceptance Criteria
```gherkin
Given five idle drivers in one H3 resolution 8 cell
When five sequential trip requests are created
Then drivers are matched by `last_assigned_at ASC` with no duplicate assignment
```

---
task_id: BACK-08
component: Trip Lifecycle
priority: High
status: Todo
estimated_hours: 18
---
# BACK-08 - Implement Trip State Machine and Route Integration

## Description
Implement customer trip creation, matching, arrival, start, completion, cancellation, rating, and route calculation.
## Technical Specifications
- Trip states: requested, matching, driver_assigned, arrived, in_progress, completed, cancelled, rated.
- Use OSRM/Valhalla pool of 4 workers, 5s timeout, Haversine fallback, encoded route storage, ETA refresh every 30s.
- Geofences: driver arrival within 100m, start soft guard 500m, completion soft guard 200m/dropoff recalculation.
- Cancellation reasons are server-enforced; race `cancel` vs `accept` is settled by DB transaction lock.
- Guard `minimum_trip_distance` default 0.1km; compare actual distance to `route_distance_meters` and flag `TRIP_ANOMALY` above 1.5x.

## Acceptance Criteria
```gherkin
Given a matching trip and a simultaneous cancel and accept
When both requests reach the backend
Then exactly one state transition commits and all parties receive the authoritative event
```

---
task_id: BACK-09
component: Cash Handshake
priority: High
status: Todo
estimated_hours: 18
---
# BACK-09 - Implement Cash Handshake, Driver Confirmation, and Disputes

## Description
Build the manual payment confirmation protocol for cash/local-transfer trips and dispute lifecycle.
## Technical Specifications
- Customer endpoint `POST /customer/trips/:id/payment/customer-answer` records whether the customer claims payment was made after seeing the fare. A `yes` answer moves payment to `pending_driver_confirmation`; a `no` answer immediately opens a dispute ticket.
- Driver endpoint `POST /driver/trips/:id/payment/driver-answer` records whether the driver claims the value was received. A `yes` answer after customer yes completes payment; a `no` answer opens a dispute ticket and freezes the payment state.
- Any contradiction, denial, or missing driver response after the configured visibility timeout creates one active `DisputeTicket`, emits customer/driver/admin/support alerts, and holds earnings until admin resolution. There is no auto-confirm in driver favor.
- Payment invariant: amount = fare + booking_fee + cancellation_fee; cash, local-transfer, and OnePay/direct-transfer settlements never store card, wallet, escrow, provider refs, OnePay tokens, callbacks, or internal balance movements.
- The backend payment record is an evidentiary ledger only: it stores selected direct method, customer claim, driver claim, timestamps, dispute state, and admin resolution. It never represents platform custody of funds and never deducts trip commission; trip commission is fixed at 0%.
- Driver receiving credentials are exposed to the customer only after `driver_assigned` commits. Rider personal sharing to the driver requires explicit per-trip consent and exposes only full name, verified phone, optional profile photo, and identity verification status; national ID number and KYC document files remain admin-only.

## Acceptance Criteria
```gherkin
Given a cash trip is pending driver confirmation
When the driver does not respond before the configured review timeout
Then the timeout worker opens a dispute, freezes earnings, and emits dispute/support notifications
```

---
task_id: BACK-10
component: KYC and Storage
priority: High
status: Todo
estimated_hours: 20
---
# BACK-10 - Implement Driver KYC, S3 Uploads, and Background Checks

## Description
Build the six-stage driver onboarding pipeline with presigned S3 uploads, document review, and vetting expiry.
## Technical Specifications
- Required driver profile fields: full name, age, gender, primary phone, backup phone, Libyan network label for each phone (`almadar`, `libyana`, or both where applicable), vehicle type, and vehicle metadata.
- Required driver-uploaded docs: license_front, license_back, vehicle_registration, insurance, profile_photo, id_front, id_back, selfie; background_check is provider-driven.
- S3 object path: `drivers/{driver_uuid}/documents/{document_type}/{upload_timestamp}_{original_filename}`; max 10MB; mime image/jpeg, image/png, application/pdf; presigned URL expiry 15 minutes.
- Background check webhook maps clear to passed and flagged to failed/rejected; final approval requires all required docs approved and background check passed. Subscription purchase remains locked until this manual admin approval succeeds.
- Vetting expires after 365 days; expiry worker resets registration to documents_pending, forces offline, and notifies driver.

## Acceptance Criteria
```gherkin
Given all eight required uploaded documents are approved and background check passed
When an admin grants final approval
Then the driver becomes verified and receives the approval WebSocket event
```

---
task_id: BACK-11
component: Driver Operations
priority: High
status: Todo
estimated_hours: 16
---
# BACK-11 - Implement Driver Status, Breaks, Rejection Penalties, and Earnings Reporting

## Description
Build online/offline guards, break enforcement, rejection demotion, and informational direct-earnings accounting. Do not build withdrawal request services for trip fares because the platform never holds rider payments.
## Technical Specifications
- Go-online guard requires verified KYC, background passed, active subscription or exemption, no suspension, non-expired docs, no unresolved cash handshake, and `registration_status=approved`.
- Breaks: prayer 20m unlimited, rest 15m 3/day, fuel_stop 15m 2/day; within 2m grace can return, timeout moves to back and emits `driver.break_timeout`.
- Rejection: decline, timeout, or disconnect during 30s dispatch increments counter; 3 rejections set `last_assigned_at=NOW()`, reset counter, emit `driver.queue_demotion`; 3 penalties in rolling 1h auto-offline for 15m.
- Customer abusive cancellation after driver acceptance creates cumulative monitoring flags and may disable cash/local-transfer eligibility. Admin compensation for a harmed driver is manual subscription-day credit, not wallet payout.
- Earnings reports aggregate 100% completed direct fares minus explicit non-cash annotations for reporting only; there is no payable balance, withdrawal request, provider transfer, or payout threshold for trip fares.

## Acceptance Criteria
```gherkin
Given a driver rejects three ride requests in the rolling window
When the third rejection is recorded
Then `last_assigned_at` is set to now and the driver receives queue demotion
```

---
task_id: BACK-12
component: Admin APIs
priority: High
status: Todo
estimated_hours: 20
---
# BACK-12 - Implement Admin Control Panel APIs
## Description
Expose secure admin APIs for analytics, KYC review, subscriptions, exemptions, vehicle types, disputes, customer flags, earnings reports, ratings, and geo-queue overrides.
## Technical Specifications
- Analytics: revenue, trips, drivers, direct-payment confirmations, surge, subscriptions, subscription-revenue, disputes, vehicle-types-usage with documented TTLs.
- Control APIs: KYC approve/reject/final, dispute assign/resolve/flag, customer block/restrict/reactivate, subscription compensation credit, rating warning/adjust/suspend, vehicle CRUD, promotional discount CRUD, support ticket operations, panic incident review, settings patch.
- Geo-queue overrides: list H3 cells/drivers, force offline with admin audit, move driver to back by setting `last_assigned_at=NOW()`.
- Dashboard aggregate H3 resolution 6 is only for visualization/surge; matching state remains resolution 8.

## Acceptance Criteria
```gherkin
Given an admin moves a driver to the back of a queue
When the action succeeds
Then `last_assigned_at` is updated and an immutable audit row records admin, h3 cell, driver, reason, and timestamp
```

---
task_id: BACK-13
component: WebSockets and Chat
priority: High
status: Todo
estimated_hours: 18
---
# BACK-13 - Implement WebSocket Sessions, Notifications, and Temporary Chat

## Description
Provide authenticated real-time event delivery plus temporary encrypted trip chat; all in-app WebRTC/VoIP signalling is out of scope and must not be implemented.
## Technical Specifications
- WebSocket upgrade validates JWT and ties session to user, role, connection id; ping/pong heartbeat every 30s; silence threshold 60s.
- Broadcast customer, driver, and admin event catalogs from shared contracts, including panic and support signals; unknown inbound types are ignored; rate limit 60/min burst 90.
- Chat session created at `driver_assigned`, active until completed/cancelled; messages encrypted with AES-256-GCM; TLS 1.3 in transit; no messages accepted after destroyed/frozen state.
- Voice communication is cellular-only through verified phone numbers exposed to the assigned counterparty; backend stores phone visibility rules and never hosts VoIP signalling, TURN/STUN coordination, call metadata, recording, or replay.
- Admin transcript access requires dispute context and immutable `chat_audit_access`.

## Acceptance Criteria
```gherkin
Given a trip is completed
When a participant attempts to send a chat message
Then the backend returns `ERR_SESSION_DESTROYED` and stores no new message
```

---
task_id: BACK-14
component: Background Jobs and Tests
priority: Medium
status: Todo
estimated_hours: 22
---
# BACK-14 - Implement BackgroundAsync Workers and Critical Tests

## Description
Build background workers, crash recovery sweepers, and integration tests for the platform's risk-heavy flows.
## Technical Specifications
- Workers: `DispatchTrip`, `ReDispatchTrip`, `ProcessPaymentEvidence`, `CashHandshakeTimeoutCheck`, `TripAcceptTimeout`, `TripWaitTimeout`, `TripRatingAutoClose`, notifications, `VerifyDocumentExpiry`, `CleanupStaleLocations`, `S3ObjectDelete`, `ArchiveNotifications`, `SubscriptionExpiryWorker`, `RecalculateSurge`, `EmailWorker`, `MyPayWebhookWorker`, `SupportTicketSlaWorker`, `PanicIncidentNotifier`, `PromotionalDiscountExpiryWorker`, `DatabaseBackupWorker`.
- Startup sweeper runs after 10s; periodic sweeper every 60s; subscription expiry runs daily 02:00 UTC; document expiry daily 03:00 UTC; surge every 5m.
- Tests: 70% unit, 20% integration, 5% contract, 5% E2E; include WAL 50 readers/1 writer, geo-queue fairness, hysteresis, cash handshake, subscription, KYC, no trip-fare payout path, OSRM fallback, state-machine illegal transitions.
- Include tests proving 3s GPS ticks mutate in-memory driver state without SQLite writes, 60s batch flush persists durable snapshots, decisive status changes persist immediately, and no WebRTC/VoIP signalling route or event is registered.
- Failed critical tasks persist for recovery; in-process task loss is mitigated by DB state sweepers.

## Acceptance Criteria
```gherkin
Given the backend restarts while trips are stuck in matching
When the startup sweeper runs
Then stale dispatch tasks are recreated or resolved within 10 seconds
```

---
task_id: BACK-15
component: Database ERD and Migration Blueprint
priority: High
status: Todo
estimated_hours: 14
---
# BACK-15 - Finalize ERD, Indexes, Constraints, and Migration Order

## Description
Convert the backend backlog into a migration-ready database blueprint before any SeaORM entity or handler is implemented.

## Technical Specifications
- Produce a table-by-table ERD covering users, drivers, vehicle types, trips, payments, subscriptions, exemptions, documents, disputes, settings, audit logs, support, panic, chat, notifications, email queue, promotions, financial audit, rating adjustments, warnings, location snapshots, and break logs.
- For each table, define primary key, foreign keys, unique constraints, CHECK constraints, nullable fields, encrypted fields, immutable audit fields, soft-delete fields, indexes, and retention rules.
- Define migration order so identity and settings precede operational tables, operational tables precede audit tables, and provider/webhook tables can be added without circular dependencies.
- Define rollback expectations for every migration; destructive rollback of production data must be documented as disallowed unless explicitly a development-only migration.
- Record SQLite WAL rules: no 3s GPS tick writes, short money/trip transactions, indexed status queries, busy timeout policy, backup-safe checkpoint strategy, and restart reconstruction from durable snapshots.

## Acceptance Criteria
```gherkin
Given a developer begins BACK-02
When they read the database blueprint
Then they can write reversible migrations and generate SeaORM entities without inventing tables, fields, indexes, or relationships
```

---
task_id: BACK-16
component: Transaction and Consistency Map
priority: High
status: Todo
estimated_hours: 12
---
# BACK-16 - Define Backend Transaction Boundaries and Race Handling

## Description
Make state-changing backend behavior deterministic by documenting the transaction boundary, lock strategy, idempotency key, and event emission rule for every critical mutation.

## Technical Specifications
- Cover registration, login token versioning, trip creation, estimate-to-booking snapshot, dispatch accept/decline/timeout, customer cancel versus driver accept race, driver arrival/start/complete, customer payment answer, driver payment answer/dispute, dispute resolution, subscription purchase/webhook activation, KYC final approval, panic activation/resolution, support ticket state changes, settings patch, customer abuse restriction, driver subscription-day credit, and geo-queue manual override.
- Each mutation must state which rows are read, which rows are locked or conditionally updated, which audit rows are appended, which events are emitted after commit, and which retries are safe.
- Idempotent provider callbacks and duplicate user commands must return the existing authoritative state instead of creating parallel records.
- In-memory driver location state must be treated as volatile matching input; durable SQLite state remains authoritative for recovery and audit.

## Acceptance Criteria
```gherkin
Given two conflicting commands reach the backend at the same time
When the transaction map is applied
Then exactly one authoritative state transition commits and all clients receive the post-commit event
```

---
task_id: BACK-17
component: Backend Module and Route Map
priority: Medium
status: Todo
estimated_hours: 8
---
# BACK-17 - Freeze Modular Monolith Boundaries Before Coding

## Description
Define the module, service, repository, worker, and route ownership map so the Loco.rs backend can be built as one coherent modular monolith.

## Technical Specifications
- Modules: `api_public`, `api_auth`, `api_customer`, `api_driver`, `api_admin`, `api_webhook`, `api_monitor`, `domain_trip`, `domain_dispatch`, `domain_payment`, `domain_subscription`, `domain_kyc`, `domain_support`, `domain_panic`, `domain_settings`, `infra_auth`, `infra_realtime`, `infra_storage`, `infra_mail`, `infra_geo`, `infra_routing`.
- Controllers may validate transport shape and call services; business rules live in services; repositories own query composition; workers own delayed and recurring jobs.
- Route map must include exact path, HTTP method, controller owner, service owner, auth mode, permission requirement, and shared contract operation id.
- WebSocket session ownership must be separate from business services; services publish domain events and realtime infrastructure handles delivery.

## Acceptance Criteria
```gherkin
Given a new backend task starts
When its route or worker is added
Then the owner module, service boundary, repository dependency, and shared contract operation id are already defined
```

## Backend Planning Blueprint

This blueprint converts the backend backlog into a buildable migration, transaction, and module plan. It is still planning work, but it removes the implementation ambiguity that would otherwise force engineers to invent schema fields or race handling inside handlers.

### Workspace and Module Structure

The backend is planned as one Rust workspace with separate `app`, `entity`, and `migration` crates. The migration crate is the source of schema evolution; generated SeaORM entities are derived artifacts and are not edited by hand. Loco.rs controllers validate transport shape and delegate to services. Services own business rules and transaction orchestration. Repositories own query composition. Workers own delayed or recurring execution. Realtime delivery is infrastructure, not domain logic.

| Layer | Modules | Responsibility |
| --- | --- | --- |
| API | `api_public`, `api_auth`, `api_customer`, `api_driver`, `api_admin`, `api_webhook`, `api_monitor` | routes, request extraction, auth guards, response mapping |
| Domain | `domain_trip`, `domain_dispatch`, `domain_payment`, `domain_subscription`, `domain_kyc`, `domain_support`, `domain_panic`, `domain_settings`, `domain_pricing` | business rules, FSM enforcement, transaction scripts, domain events |
| Repositories | `repo_identity`, `repo_trip`, `repo_driver`, `repo_finance`, `repo_support`, `repo_admin`, `repo_audit` | SeaORM queries, conditional updates, projections |
| Infrastructure | `infra_auth`, `infra_realtime`, `infra_storage`, `infra_mail`, `infra_geo`, `infra_routing`, `infra_settings`, `infra_jobs` | JWT, WebSocket sessions, S3-compatible storage, SMTP, H3, OSRM/Valhalla, settings cache, workers |

### Migration Blueprint

Migration order is fixed to avoid circular dependencies:

1. Identity and auth: `users`, `refresh_tokens`, `auth_audit_log`.
2. Settings and catalog: `system_settings`, `setting_audit_log`, `vehicle_types`, `promotional_discounts`.
3. Driver profile and KYC: `drivers`, `driver_documents`, `driver_background_checks`, `driver_warnings`.
4. Subscription and exemptions: `driver_subscriptions`, `subscription_exemptions`, `mypay_transactions`.
5. Operational trip core: `trips`, `dispatch_offers`, `driver_queue_markers`, `location_snapshots`, `driver_break_logs`.
6. Payments and finance evidence: `payments`, `financial_audit`, `rating_adjustment_log`.
7. Support, panic, and disputes: `support_tickets`, `support_messages`, `support_audit_log`, `panic_incidents`, `panic_audit_log`, `dispute_tickets`, `dispute_messages`, `direct_p2p_visibility_audit`, `direct_p2p_violation_points`.
8. Realtime and notifications: `notifications`, `chat_session`, `chat_message`, `chat_audit_access`.
9. Email and jobs: `email_queue`, `email_delivery_log`, `job_recovery_records`.
10. Monitoring read support: `monitor_alerts`, optional aggregate cache tables that can be rebuilt.

Rollback rules: development rollbacks may drop new tables in reverse order. Production rollbacks must be non-destructive unless the migration is explicitly marked development-only. Data-shape corrections use forward migrations.

### Table Blueprint

| Table | Primary fields | Constraints and indexes | Retention |
| --- | --- | --- | --- |
| `users` | `id`, `email`, `phone`, optional `full_name`, `password_hash`, `gender`, `role`, `token_version`, `is_active`, `cash_disabled_at`, `cash_disabled_reason`, `created_at`, `updated_at` | unique `email`, unique `phone`, CHECK role/gender, index `role,is_active`, index `cash_disabled_at` | permanent with soft disable |
| `refresh_tokens` | `id`, `user_id`, `token_hash`, `expires_at`, `revoked_at`, `created_at` | FK user, unique token hash, index `user_id,revoked_at` | purge expired after 90d |
| `drivers` | `id`, `user_id`, `full_name`, `age`, `primary_phone`, `primary_phone_network`, `backup_phone`, `backup_phone_network`, `registration_status`, `is_verified`, `driver_status`, `rating`, `vehicle_type_id`, `h3_cell_8`, `last_assigned_at`, `suspended_until` | unique `user_id`, FK vehicle type, CHECK age/network/gender through user, index `driver_status,h3_cell_8,last_assigned_at`, index `driver_status,h3_cell_8,gender,last_assigned_at` through join/projection | permanent |
| `driver_documents` | `id`, `driver_id`, `doc_type`, `status`, `object_key`, `mime_type`, `expires_at`, `rejection_count`, `reviewed_by`, `reviewed_at` | unique active `driver_id,doc_type`, CHECK doc/status, index `status,expires_at` | object lifecycle after expiry plus audit |
| `driver_background_checks` | `id`, `driver_id`, `provider_ref`, `status`, `raw_result_encrypted`, `expires_at` | unique active driver check, encrypted raw result | 7y audit |
| `vehicle_types` | `id`, `name_key`, localized names, icon, `max_passengers`, `sort_order`, `is_active`, `deleted_at` | unique `name_key`, CHECK max_passengers > 0 | permanent soft delete |
| `vehicle_type_pricing_cards` | `id`, `vehicle_type_id`, `gender`, `request_base_fare`, `distance_rate_per_km`, `time_rate_interval_minutes`, `time_rate_per_interval`, `minimum_fare`, `surge_enabled`, `created_at`, `updated_at` | unique `vehicle_type_id,gender`, CHECK non-negative money, CHECK interval > 0, allows time rate zero | permanent with audit |
| `promotional_discounts` | `id`, `vehicle_type_id`, `percentage`, `valid_from`, `valid_to`, `is_active`, `created_by` | no overlapping active scope, CHECK 1-100, index `vehicle_type_id,is_active,valid_to` | 2y |
| `system_settings` | `key`, `value_type`, `value_json`, `encrypted_value`, `min_value`, `max_value`, `updated_by`, `version` | unique key, CHECK type, encrypted secret fields | permanent |
| `setting_audit_log` | `id`, `key`, `old_value_json`, `new_value_json`, `actor_id`, `reason`, `created_at` | append-only, index `key,created_at` | 7y |
| `driver_subscriptions` | `id`, `driver_id`, `plan`, `status`, `amount`, `currency`, `start_at`, `end_at`, `grace_period_end`, `auto_renew`, `provider_token` | one active-like subscription per driver, index `driver_id,status,end_at` | 7y |
| `subscription_exemptions` | `id`, `driver_id`, `type`, `percentage`, `valid_from`, `valid_to`, `reason_type`, `financial_impact`, `created_by`, `admin_reason` | no overlapping active exemption, CHECK percentage 1-100, reason required | 7y |
| `subscription_day_credits` | `id`, `driver_id`, `subscription_id`, `days_added`, `reason`, `linked_trip_id`, `linked_customer_id`, `created_by`, `created_at` | CHECK days_added > 0, FK active subscription when present, immutable audit | 7y |
| `mypay_transactions` | `id`, `subscription_id`, `token`, `trx_ref`, `transaction_id`, `status`, `amount`, `currency`, `payload_hash` | unique token, unique provider transaction when present | 7y |
| `trips` | `id`, `customer_id`, `driver_id`, `vehicle_type_id`, `requested_gender`, `status`, pickup/dropoff JSON, `pickup_h3_cell_8`, fare snapshot, `route_encoded`, cancellation metadata, priority rematch flag, timestamps | index `customer_id,status`, `driver_id,status`, `pickup_h3_cell_8,requested_gender,status`; CHECK status/gender | 7y |
| `dispatch_offers` | `id`, `trip_id`, `driver_id`, `status`, `expires_at`, `accepted_at`, `declined_at`, `fare_hidden_until_accept` | unique active offer per trip/driver, index `driver_id,status,expires_at`; expires at 30s by setting | 2y |
| `driver_queue_markers` | `driver_id`, `h3_cell_8`, `gender`, `last_assigned_at`, `rejection_count`, `penalty_count_window`, `updated_at` | PK driver, index `h3_cell_8,gender,last_assigned_at` | current plus audit |
| `location_snapshots` | `id`, `driver_id`, `trip_id`, `lat`, `lng`, `heading`, `speed`, `accuracy`, `reason`, `created_at` | index `driver_id,created_at`, `trip_id,created_at`; no 3s tick writes | 30-90d configurable |
| `driver_break_logs` | `id`, `driver_id`, `break_type`, `started_at`, `ended_at`, `timed_out`, `queue_effect` | index `driver_id,started_at` | 2y |
| `payments` | `id`, `trip_id`, `method`, `status`, `cash_handshake_status`, amounts, `commission_rate`, `platform_collected_amount`, `customer_payment_answer`, `customer_answered_at`, `driver_received_answer`, `driver_answered_at`, `confirmed_at`, `disputed_at` | unique trip payment, CHECK method/status/answers, CHECK commission_rate = 0 for trips, CHECK platform_collected_amount = 0 for trips, index `status,created_at` | 7y |
| `financial_audit` | `id`, `actor_id`, `subject_type`, `subject_id`, `category`, `amount`, `reason`, `created_at` | append-only, index subject and date | 7y |
| `dispute_tickets` | `id`, `trip_id`, `payment_id`, `status`, `reason`, `assigned_to`, `resolution`, `resolved_at` | one active dispute per payment, index `status,created_at` | 7y |
| `direct_p2p_visibility_audit` | `id`, `trip_id`, `viewer_user_id`, `viewer_role`, `subject_user_id`, `field_group`, `consent_id`, `visible_from`, `visible_until`, `created_at` | append-only, CHECK field_group, index `trip_id,created_at` | 7y |
| `direct_p2p_violation_points` | `id`, `user_id`, `trip_id`, `dispute_id`, `actor_type`, `points`, `reason`, `created_by`, `created_at`, `decays_at` | append-only, CHECK points nonzero, index `user_id,decays_at` | 7y |
| `support_tickets` | `id`, `requester_id`, `requester_type`, `status`, `priority`, `subject`, `linked_trip_id`, `linked_panic_id`, `assignee_id` | index `status,priority,created_at` | 5y |
| `support_messages` | `id`, `ticket_id`, `actor_id`, `actor_type`, `visibility`, `body_encrypted`, `created_at` | FK ticket, CHECK visibility, index `ticket_id,created_at` | 5y |
| `panic_incidents` | `id`, `trip_id`, `actor_id`, `actor_type`, `status`, latest location, `severity`, `created_at`, `resolved_at` | one active incident per trip+actor, index `status,created_at` | 7y |
| `chat_session` | `id`, `trip_id`, `status`, `created_at`, `destroyed_at` | unique trip, CHECK status | purge content after policy |
| `chat_message` | `id`, `session_id`, `sender_id`, `ciphertext`, `nonce`, `created_at` | FK session, encrypted body | short retention unless dispute |
| `chat_audit_access` | `id`, `session_id`, `admin_id`, `dispute_id`, `reason`, `created_at` | append-only | 7y |
| `email_queue` | `id`, `template`, `recipient`, `payload_json`, `status`, `attempts`, `next_attempt_at` | index `status,next_attempt_at` | purge sent after 90d |
| `email_delivery_log` | `id`, `email_queue_id`, `status`, `provider_response`, `created_at` | append-only | 1y |

SQLite stores Decimal values as strings in canonical scale or integer minor units where the contract explicitly says so. The migration must add CHECK constraints for enum values and non-negative money. Every status query used by workers must be indexed before worker implementation.

### SQLite WAL Discipline

The database opens with WAL mode, `busy_timeout`, foreign keys on, and application-level transaction budgets. WAL supports concurrent readers with a single writer, so write frequency is treated as a product constraint. Live 3s GPS ticks update in-memory matching state and WebSocket monitor projections; SQLite receives decisive snapshots on status/trip transitions and a 60s asynchronous batch flush. Money, dispatch, and trip mutations must be short transactions with no network calls inside the transaction. Checkpoints run outside hot request paths and backup jobs capture database, WAL, SHM, uploads, and manifest metadata from a consistent read boundary.

### Critical Transaction Map

| Mutation | Lock or conditional update | Writes | Event timing | Idempotency |
| --- | --- | --- | --- | --- |
| registration | unique email/phone insert | `users`, optional auth audit | none | unique natural keys |
| login | read user, update token version only on security action | `refresh_tokens`, auth audit | none | not idempotent |
| trip create | conditional no active trip for customer and cash eligibility check | `trips`, `payments`, trip event | after commit `trip.status_changed` | `Idempotency-Key` |
| estimate-to-booking | quote snapshot copied into trip including `requested_gender` and pricing card id | `trips.fare_snapshot` | after commit | quote expires after 2m |
| dispatch accept | conditional update offer `pending -> accepted` and trip `matching -> driver_assigned`; same-gender driver enforced | offer, trip, queue marker | after commit assignment events with fare revealed to driver | offer id |
| dispatch decline/timeout | conditional offer update after 30s or explicit decline | offer, queue marker, audit | after commit demotion if needed | offer id |
| cancel vs accept race | one conditional trip state transition wins | trip, payment fee if any | after commit authoritative event | trip id command key |
| arrive/start/complete | conditional trip state update | trip timestamps, location snapshot, event log | after commit | state conditional |
| customer payment answer | payment `pending_customer -> pending_driver_confirmation` on yes, or disputed on no | payment, dispute/support ticket when denied | after commit `payment.awaiting_driver_confirmation` or `payment.disputed` | payment id |
| driver payment answer | payment pending confirmation -> completed on yes, or disputed on no/timeout | payment, dispute/support ticket, earnings hold | after commit `payment.confirmed` or `payment.disputed` | payment id |
| driver dispute | payment pending confirmation -> disputed if no active dispute | payment, dispute, audit | after commit `payment.disputed` | one active dispute |
| dispute resolve | dispute conditional terminal update | dispute, payment, customer flags, financial audit | after commit dispute/payment events | dispute id |
| direct P2P console read | read trip/payment/dispute/visibility audit projections only | no domain mutation | no event | safe read |
| rider info consent change | customer toggles per-trip share consent | visibility audit row | after commit `direct_p2p.rider_info_consent_changed` | trip+customer |
| direct P2P violation adjustment | admin records violation points from dispute evidence | violation row, user restriction if threshold met | after commit `direct_p2p.violation_points_changed` | user+dispute |
| subscription purchase | require `registration_status=approved`; reuse or create pending transaction | subscription, mypay transaction | after commit checkout response | pending token |
| MyPay webhook | unique provider transaction conditional | transaction, subscription, audit | after commit `driver.subscription_activated` | transaction id/token |
| KYC final approval | driver status conditional with docs/background checks | driver, KYC audit | after commit `driver.approved` | driver id |
| panic activation | unique active incident per trip actor | panic incident, audit | after commit `panic.activated` | trip+actor |
| support state change | ticket status conditional | ticket, support audit, message optional | after commit support event | ticket version |
| settings patch | compare setting version | setting, audit | after commit `settings.changed` | key+version |
| geo-queue override | driver queue marker update | marker, admin audit | after commit monitor event | driver id+admin action |
| customer abusive cancellation flag | conditional customer flag increment | user/customer flag audit, optional cash restriction | after commit customer/support event | customer id+trip id |
| driver subscription day credit | admin adds days to active subscription or creates credit ledger | subscription, `subscription_day_credits`, financial audit | after commit `driver.subscription_days_credited` | credit id |

No transaction may emit WebSocket events, call MyPay, call SMTP, call S3, or call OSRM before commit. External calls either happen before a transaction with no durable side effect, or after commit through a worker that can retry.

### Route Ownership Map

| Route group | Owner controller | Service | Repository | Shared operation ids |
| --- | --- | --- | --- | --- |
| `/api/v1/auth/*` | `api_auth::auth_controller` | `infra_auth::auth_service` | `repo_identity` | `auth.*` |
| `/api/v1/vehicle-types` | `api_public::catalog_controller` | `domain_pricing::vehicle_type_service` | `repo_admin` | `catalog.listVehicleTypes` |
| `/api/v1/customer/*` | `api_customer::trip_controller` | `domain_trip`, `domain_payment`, `domain_panic` | `repo_trip`, `repo_finance` | `customer.*` |
| `/api/v1/driver/status` and location | `api_driver::status_controller` | `domain_dispatch`, `infra_geo` | `repo_driver` | `driver.setStatus`, `driver.putLocation` |
| `/api/v1/driver/trips/*` | `api_driver::trip_controller` | `domain_trip`, `domain_payment` | `repo_trip`, `repo_finance` | `driver.*Trip`, `driver.*Payment` |
| `/api/v1/driver/documents/*` | `api_driver::kyc_controller` | `domain_kyc`, `infra_storage` | `repo_driver` | driver document operations |
| `/api/v1/driver/subscriptions/*` | `api_driver::subscription_controller` | `domain_subscription` | `repo_finance` | driver subscription operations |
| `/api/v1/support/*` | `api_customer/api_driver/api_admin::support_controller` | `domain_support` | `repo_support` | `support.*` |
| `/api/v1/admin/analytics/*` | `api_admin::analytics_controller` | `api_monitor::analytics_service` | read projections | `admin.analytics*` |
| `/api/v1/admin/settings/*` | `api_admin::settings_controller` | `domain_settings`, `infra_settings` | `repo_admin`, `repo_audit` | `admin.patchSetting` |
| `/api/v1/admin/drivers/*` | `api_admin::driver_controller` | `domain_kyc`, `domain_subscription`, `domain_dispatch` | `repo_driver` | admin driver operations |
| `/api/v1/admin/disputes/*` | `api_admin::dispute_controller` | `domain_payment` | `repo_finance`, `repo_support` | admin dispute operations |
| `/api/v1/admin/trips/:id/direct-p2p-console` | `api_admin::direct_p2p_console_controller` | `domain_payment`, `domain_support` | `repo_trip`, `repo_finance`, `repo_audit` | `admin.getDirectP2PSettlementConsole` |
| `/api/v1/admin/h3-cells/*` | `api_monitor::h3_controller` | `domain_dispatch`, `infra_geo` | `repo_driver`, `repo_audit` | admin H3 operations |
| `/api/v1/webhooks/mypay` | `api_webhook::mypay_controller` | `domain_subscription` | `repo_finance` | `webhook.mypay` |

### Worker Ownership Map

| Worker | Owner domain | Durable source | Retry rule |
| --- | --- | --- | --- |
| `DispatchTrip` / `ReDispatchTrip` | `domain_dispatch` | `trips`, `dispatch_offers`, in-memory H3 state | retry until timeout or no candidates |
| `TripAcceptTimeout` | `domain_dispatch` | pending offer expiry | idempotent offer timeout |
| `CashHandshakeTimeoutCheck` | `domain_payment` | payment pending confirmation | open dispute once; never auto-confirm |
| `SubscriptionExpiryWorker` | `domain_subscription` | subscription end/grace dates | daily idempotent transition |
| `MyPayWebhookWorker` | `domain_subscription` | webhook inbox/transactions | retry transient provider failures |
| `VerifyDocumentExpiry` | `domain_kyc` | document expiry dates | force offline once per expiry |
| `EmailWorker` | `infra_mail` | `email_queue` | bounded backoff |
| `SupportTicketSlaWorker` | `domain_support` | ticket SLA fields | escalate once per threshold |
| `PanicIncidentNotifier` | `domain_panic` | active panic incidents | repeat escalation by configured interval |
| `DatabaseBackupWorker` | `infra_jobs` | configured backup schedule | alert on failure, never mutate source |

### Libya Local Operating Rules

Dispatch queues are partitioned by H3 resolution 8 and gender. The matching service must never cross gender partitions to satisfy demand. A female customer request searches female drivers only; a male customer request searches male drivers only. If the queue is empty after configured ring expansion, the customer receives the no-driver flow and the system records the same-gender shortage for operations analytics.

Driver offers last 30 seconds. During the offer countdown the driver sees the destination/route context clearly enough to decide operational feasibility, but does not see fare, total price, booking fee, promotion, or expected direct earnings. The accepted-trip payload reveals the authoritative fare snapshot immediately after the accept transaction commits. Timeout, explicit decline, or disconnect during the 30-second offer window counts as rejection input for the penalty service.

Trip settlement is direct between customer and driver through cash, direct bank/local transfer, or OnePay/direct transfer. The platform does not integrate OnePay for trip fares, does not receive webhooks for trip settlement, does not hold balances, and does not mediate money movement. Admin dispute tools record behavior, evidence, and customer violation points to protect driver community operations.

The Direct P2P Settlement Console is a production read/control surface over real trip records only. It must not register simulation endpoints, fake state mutation, seeded demo trip selection, artificial bank-transfer confirmation, or operator-created payment outcomes. Operators may assign/review/resolve disputes, record violation points, restrict direct payment eligibility, and grant subscription-day compensation with audit evidence.

Customer cancellation after driver acceptance is classified by the backend using timing, driver travel progress, repeat behavior, and operator review. Abusive cancellation flags move the customer into monitoring, then warning, then cash/local-transfer restriction, then full operational suspension if thresholds are met. Driver compensation for proven harm is manual subscription-day credit or exemption through admin workflows; no customer wallet debit or platform escrow is introduced.

Driver cancellation or vehicle breakdown cancels the active trip, records the driver-side reason, and returns the customer to matching with priority rematch metadata so the next dispatch attempt ranks ahead of normal new requests within the same gender and H3 search policy. Admins may grant full subscription exemptions for one or two months, or another configured period, only with a mandatory reason and financial audit record.
