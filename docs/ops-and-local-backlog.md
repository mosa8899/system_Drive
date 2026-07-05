---
task_id: OPS-01
component: Deployment
priority: High
status: Todo
estimated_hours: 12
---
# OPS-01 - Build Dockerized Deployment, Nginx Routing, and TLS Termination
## Description
Package the backend and both front-end shells into a Docker Compose stack with reverse proxying, TLS, and persistent SQLite volumes.

## Technical Specifications
- Compose services for the API, admin preview, client preview, nginx, and scheduled maintenance jobs.
- Mount persistent volumes for SQLite, uploads, and backups so WAL files survive container restarts.
- Nginx terminates TLS, forwards WebSocket upgrades, and serves static assets with cache-safe headers.
- Environment variables drive runtime configuration; secrets stay out of images and source control.

## Acceptance Criteria
```gherkin
Given the compose stack starts on a clean host
When the proxy and app services are healthy
Then HTTPS, WebSocket upgrades, and SQLite persistence all work through one deployment entrypoint
```

---
task_id: OPS-02
component: Backups
priority: High
status: Todo
estimated_hours: 10
---
# OPS-02 - Build SQLite WAL Backup, Restore, and Verification Jobs
## Description
Create scheduled backup tooling for SQLite WAL mode, uploads, and restore validation.

## Technical Specifications
- Perform snapshot backups from a read transaction so WAL-consistent state is captured safely.
- Copy the main database, WAL files, and required asset folders into timestamped backup sets.
- Provide a restore script that validates the latest backup before it is promoted for disaster recovery.
- Log backup success, failure, and retention cleanup without mutating production state during the copy path.

## Acceptance Criteria
```gherkin
Given a scheduled backup runs
When the snapshot completes
Then a restore test can recover the latest SQLite state and attached assets without corruption
```

---
task_id: OPS-03
component: CI/CD
priority: High
status: Todo
estimated_hours: 10
---
# OPS-03 - Build CI/CD Pipelines and Release Gates
## Description
Automate build, lint, test, migration, and packaging checks before any deployable artifact is published.

## Technical Specifications
- Use GitHub Actions to run backend, shared-contract, and frontend validation on every pull request.
- Block merges on failing schema checks, tests, or migration generation drift.
- Publish versioned build artifacts and deployment manifests only after the validation stage passes.
- Keep release jobs deterministic so the same commit always produces the same artifact set.

## Acceptance Criteria
```gherkin
Given a pull request changes contracts or code
When CI runs
Then the pipeline fails fast on broken tests, schema drift, or migration issues before release artifacts are produced
```

---
task_id: OPS-04
component: Environment Config
priority: High
status: Todo
estimated_hours: 8
---
# OPS-04 - Build Environment and Secrets Management Conventions
## Description
Define the runtime environment contract, `.env` layout, and encrypted operational settings boundaries.

## Technical Specifications
- Document required environment variables for local, staging, and production execution paths.
- Keep mutable runtime values in `system_settings` and keep host-level secrets in environment or secret stores.
- Encrypt sensitive stored settings at rest, mask them in reads, and refresh caches on `settings.changed`.
- Make SMTP, MyPay, storage, and deployment configuration discoverable without hardcoding values in app code.

## Acceptance Criteria
```gherkin
Given a new environment is provisioned
When the app boots
Then all required variables are discoverable, masked settings stay encrypted, and runtime config reloads cleanly
```

---
task_id: PAY-01
component: MyPay Checkout
priority: High
status: Todo
estimated_hours: 14
---
# PAY-01 - Build MyPay Subscription Checkout and Payment Link Redirect
## Description
Create the subscription checkout flow that uses MyPay hosted payment links instead of Stripe or PayPal.

## Technical Specifications
- Obtain a MyPay access token from `POST /authentication/token` using the merchant credentials from the dashboard.
- Create subscription payments with `POST /payment/create`, passing `amount`, `currency=LYD`, `return_url`, and `cancel_url`.
- Store the returned `token` and `payment_url`, then redirect the user to the hosted MyPay checkout page.
- Keep the driver subscription request idempotent so a refresh or relaunch resumes the same pending transaction.
- MyPay is used only for driver subscription checkout. Customer trip fares are never routed through MyPay, wallet balance, card storage, platform escrow, or any platform-owned payment account.
- OnePay may be shown only as a rider-driver direct transfer option. It is not a platform provider integration, has no webhook, no token storage, no reconciliation job, and no custody relationship in the platform.
- Subscription checkout must reject unapproved drivers with the shared pending-approval error until admin KYC final approval is complete.

## Acceptance Criteria
```gherkin
Given a driver starts a subscription purchase
When MyPay returns a payment URL
Then the app opens the hosted checkout and preserves the pending payment reference for resume
```

---
task_id: PAY-02
component: MyPay Webhooks
priority: High
status: Todo
estimated_hours: 12
---
# PAY-02 - Build MyPay Webhook Reconciliation and Subscription Activation
## Description
Verify MyPay webhook signatures, reconcile successful payments, and activate the subscription only after the provider confirms the transaction.

## Technical Specifications
- Verify the `X-MyPay-Signature` header with the webhook secret and reject any payload that fails HMAC validation.
- Handle `payment.success` payloads containing `transaction_id`, `token`, `trx_ref`, `status`, `gateway`, `amount`, and `currency`.
- Treat the MyPay webhook as authoritative for activation, while the `return_url` and `cancel_url` redirects only restore app state.
- Make webhook handling idempotent so duplicate notifications do not create duplicate subscriptions or audit rows.

## Acceptance Criteria
```gherkin
Given MyPay sends a valid success webhook
When the backend processes the notification
Then the subscription activates once, the webhook is acknowledged, and the app can resume from the stored reference
```

---
task_id: PAY-03
component: Promotional Discounts
priority: High
status: Todo
estimated_hours: 10
---
# PAY-03 - Build Promotional Discounts and Pricing Integration
## Description
Create the promotional discount model and apply it in the pricing pipeline so rider-facing amounts show clear LYD reductions.

## Technical Specifications
- Store percentage-based discounts with `vehicle_type_id`, `valid_from`, `valid_to`, and `is_active`.
- Reject overlapping active discounts for the same scope when the business rules disallow duplicate promos.
- Apply the discount in the server-authoritative fare quote before the final booking confirmation.
- Surface both the original fare and the discounted fare so customers can see the promo value explicitly.

## Acceptance Criteria
```gherkin
Given a promo discount is active for a vehicle type
When a fare estimate is generated
Then the UI shows the pre-discount and discounted LYD totals consistently
```

---
task_id: SVC-01
component: SMTP Email Worker
priority: High
status: Todo
estimated_hours: 12
---
# SVC-01 - Build SMTP Email Queue and Delivery Worker
## Description
Create the queued email delivery layer for verification, password reset, and notification emails.

## Technical Specifications
- Store SMTP host, port, username, encrypted password, encryption mode, from address, and from name in `system_settings`.
- Cache SMTP configuration at runtime and refresh it immediately when `settings.changed` is broadcast.
- Enqueue emails for registration confirmation, password reset, subscription notices, and support communications.
- Retry transient delivery failures with bounded backoff and keep delivery logs for auditability.

## Acceptance Criteria
```gherkin
Given SMTP settings change in the admin UI
When the worker processes the next email
Then the worker uses the refreshed cached config and sends the message without restarting the service
```

---
task_id: SVC-02
component: Support Tickets
priority: High
status: Todo
estimated_hours: 14
---
# SVC-02 - Build Support Ticket CRUD, Assignment, and Resolution Services
## Description
Create the support ticket domain for customers, drivers, and back-office staff with assignment and message threading.

## Technical Specifications
- Persist `support_tickets` and `support_messages` with actor, subject, status, priority, and linked trip or panic context.
- Support statuses should cover open, assigned, waiting_customer, resolved, and closed flows.
- Allow authenticated users to open tickets, append messages, and follow ticket progress without exposing internal-only notes.
- Record ticket assignment, resolution, and SLA transitions in immutable audit history.

## Acceptance Criteria
```gherkin
Given a customer or driver opens a support ticket
When an agent assigns and resolves it
Then the ticket thread stays intact and the audit trail records each state transition
```

---
task_id: SVC-03
component: Support Dashboard
priority: High
status: Todo
estimated_hours: 12
---
# SVC-03 - Build Support Ticket Admin Dashboard Panel

## Description
Add the admin support console for queue triage, assignment, response templates, and resolution tracking.

## Technical Specifications
- Provide searchable queues by ticket type, priority, assignee, status, and linked trip or panic incident.
- Show full thread history, internal notes, and SLA timers while hiding fields that are not meant for the requester.
- Support reassign, escalate, resolve, and reopen actions with permission-gated controls.
- Keep the panel linked to the same audit and RBAC model as the rest of the dashboard.

## Acceptance Criteria
```gherkin
Given an admin opens the support console
When a ticket is selected
Then the queue, thread, assignee controls, and SLA state are all visible in one workflow
```

---
task_id: SVC-04
component: Panic Backend
priority: High
status: Todo
estimated_hours: 14
---
# SVC-04 - Build Panic Button Backend Endpoints and WebSocket Events

## Description
Create the emergency incident service for active trips and expose it through authenticated panic endpoints.

## Technical Specifications
- Add `POST /customer/trips/:id/panic` and `POST /driver/trips/:id/panic` for active-trip emergency reporting.
- Persist incident metadata with actor, trip, coordinates, severity, timestamps, and resolved status.
- Broadcast `panic.activated` and `panic.resolved` so all connected apps can react immediately.
- Rate-limit and deduplicate active incidents so repeated taps do not create parallel emergency records.

## Acceptance Criteria
```gherkin
Given a user presses the panic button during an active trip
When the backend accepts the request
Then one incident is created, the websocket event is broadcast, and the trip context is linked to the emergency record
```

---
task_id: SVC-05
component: Panic Dashboard
priority: High
status: Todo
estimated_hours: 12
---
# SVC-05 - Build Panic Incident Admin Dashboard and Live Map

## Description
Create the operator-facing emergency view with live coordinates, incident queueing, and resolution controls.

## Technical Specifications
- Display active incidents on a live map with the latest coordinates and linked trip or driver context.
- Provide assign, acknowledge, resolve, and escalate actions with full audit logging.
- Highlight the emergency item separately from regular alerts so operators can triage it immediately.
- Keep the workflow permission-gated and visible only to staff with the correct incident-management rights.

## Acceptance Criteria
```gherkin
Given a panic incident is active
When an operator opens the emergency dashboard
Then the live map, incident metadata, and resolution actions are visible together
```

---
task_id: SVC-06
component: App Emergency UI
priority: High
status: Todo
estimated_hours: 12
---
# SVC-06 - Build Driver and Customer Emergency and Support Surfaces

## Description
Add the app-level panic button, confirmation dialogs, and support ticket entry points on the active trip and tracking screens.

## Technical Specifications
- Place the panic button only on active-trip or live-tracking screens so it never competes with normal booking flow.
- Confirm the emergency action before submission and keep the UI locked to the incident state after activation.
- Provide a support ticket entry point that opens the user into the ticket composer or the active ticket thread.
- Ensure the same surface works in both customer and driver apps with role-appropriate labels and copy.

## Acceptance Criteria
```gherkin
Given a customer or driver is on an active trip screen
When they open the emergency or support surface
Then they can trigger the correct action without leaving the trip recovery context
```

---
task_id: TST-01
component: Integration Tests
priority: Medium
status: Todo
estimated_hours: 14
---
# TST-01 - Add Integration Tests for MyPay, SMTP, Panic, Support, and Promo Flows

## Description
Cover the cross-cutting services that were moved into the sixth backlog so the new planning decisions stay executable.

## Technical Specifications
- Test MyPay token creation, payment link generation, webhook signature verification, and idempotent activation.
- Test that MyPay checkout cannot be created for customer trip fares or unapproved drivers.
- Test SMTP cache refresh, secret masking, email queue retries, and notification delivery paths.
- Test promotional discount creation, overlap validation, and pricing breakdown output.
- Test panic activation, incident resolution, support ticket assignment, gender-segregated H3 dispatch, 30-second fare-hidden driver offer, cash payment denial dispute creation, manual subscription-day credit, and live map propagation from the admin side.
- Test Direct P2P Settlement Console as a production surface: driver receiving credentials must be absent before driver acceptance and visible to the rider only after `driver_assigned`; rider shared information must appear to the driver only after explicit per-trip consent; the driver must never receive national ID number, ID images, KYC files, or raw identity documents.
- Test that the Direct P2P Settlement Console contains no simulation, demo, seeded-trip, fake transfer, fake trip-ending, wallet, payout, refund, withdrawal, or platform transfer controls. The console may read real trip settlement state, assign/review/resolve disputes, record violation points, restrict direct-payment eligibility, and grant subscription-day compensation only.
- Test that a Direct P2P dispute opens from rider denial, driver denial, contradictory answers, or operational timeout, and that the admin resolution writes immutable audit history plus violation points without creating any platform-held money movement.

## Acceptance Criteria
```gherkin
Given the integration suite runs
When MyPay, SMTP, panic, support, and promo scenarios execute
Then the shared contracts and service boundaries stay consistent with the backlog
```

---
task_id: OPS-05
component: Environment Runbooks
priority: High
status: Todo
estimated_hours: 8
---
# OPS-05 - Finalize Local, Staging, and Production Runbooks

## Description
Create implementation-ready operational planning for environments, secrets, provider configuration, runtime settings, and supportability before code is built.

## Technical Specifications
- Define environment matrices for local, staging, and production covering API host, dashboard host, customer app host, driver app host, database path, upload path, backup path, JWT secrets, encryption keys, MyPay credentials, SMTP settings, S3-compatible storage, OSRM/Valhalla, TLS, and log level.
- Define which values live in host environment variables, which values live in encrypted `system_settings`, and which values are development-only defaults.
- Define startup health checks for database connectivity, WAL mode, migration status, settings cache, email worker, MyPay webhook secret presence, upload storage, OSRM/Valhalla availability, and WebSocket readiness.
- Define incident runbooks for failed backup, failed restore verification, stuck dispatch queue, MyPay webhook outage, SMTP outage, SQLite busy timeout spikes, GPS monitor degradation, support SLA breach, and active panic incident escalation.

## Acceptance Criteria
```gherkin
Given a new environment is provisioned
When the runbook is followed
Then operators can configure, boot, validate, monitor, back up, and recover the platform without reading application source code
```

---
task_id: OPS-06
component: Release and Planning Exit Gate
priority: High
status: Todo
estimated_hours: 8
---
# OPS-06 - Define the Planning-to-Implementation Exit Gate

## Description
Set a formal checkpoint that prevents implementation from starting until planning artifacts are complete, internally consistent, and testable.

## Technical Specifications
- Require completed shared OpenAPI/WebSocket specification, FSM transition tables, ERD/migration blueprint, transaction map, route/screen blueprints, dashboard permission matrix, environment runbooks, and provider assumption register.
- Require every MVP task to have acceptance criteria linked to contract fixtures and at least one test category: unit, integration, contract, E2E, or operational verification.
- Require unresolved provider assumptions for MyPay, SMTP, S3-compatible storage, mobile geolocation permissions, and OSRM/Valhalla to be marked as blockers or explicit implementation risks.
- Require a single MVP scope declaration: auth, vehicle catalog, customer booking, driver online/dispatch/trip, cash handshake, admin monitor, settings, subscription through MyPay, support, panic, backup, and CI gates.

## Acceptance Criteria
```gherkin
Given the team wants to start implementation
When the exit gate is reviewed
Then every required planning artifact is complete or explicitly accepted as a documented implementation risk
```

## Operations Planning Blueprint

Operations planning is part of the product architecture. The platform is not implementation-ready until a developer can boot it locally, an operator can configure staging, and a maintainer can restore production without reading source code.

### Environment Matrix

| Concern | Local | Staging | Production |
| --- | --- | --- | --- |
| API host | `http://localhost:5150` | TLS domain under staging | TLS production domain |
| Admin host | Vite/Tauri preview | staging dashboard domain | production dashboard domain |
| Customer app | desktop dev build with simulator | signed preview build | signed release build |
| Driver app | desktop dev build with simulator | signed preview build | signed release build |
| Database path | local SQLite file | persistent mounted volume | persistent encrypted host volume where available |
| WAL files | same directory as DB | mounted with DB | mounted with DB and included in backup |
| Upload path | local S3-compatible bucket or filesystem adapter | staging bucket | production S3-compatible bucket |
| Backup path | local `backups/` | staging backup bucket/volume | production backup bucket/volume with retention |
| JWT secrets | `.env.local` dev secret | secret store or protected env | secret store or protected env |
| AES keys | dev-only generated key | protected env | protected env with rotation plan |
| MyPay | sandbox credentials if available | sandbox/staging merchant | production merchant |
| SMTP | local capture server | staging SMTP account | production SMTP account |
| Routing | OSRM/Valhalla local or fallback | staging routing service | production routing service with fallback |
| TLS | optional | required | required |
| Log level | debug | info | info/warn with request ids |

Values that rarely change and must exist at boot live in environment variables: database path, JWT signing secret, AES master key, MyPay merchant credential seed, MyPay webhook secret, S3 endpoint credentials, SMTP bootstrap fallback, public host URLs, and log level. Mutable business settings live in encrypted or typed `system_settings`: fares, timeouts, break limits, subscription prices, SMTP runtime values, subscription compensation limits, dispute windows, hysteresis defaults, and promotion behavior.

Local operating settings must include `driver_accept_timeout_seconds=30`, customer cancellation abuse thresholds, cash/local-transfer restriction thresholds, same-gender matching enforcement, subscription-day compensation limits, and default one-month/two-month full exemption presets. These values are operational settings, not hardcoded UI constants.

### Startup Health Checks

The readiness endpoint is healthy only when database connectivity works, migrations are current, WAL mode is active, foreign keys are enabled, settings cache is loaded, required secrets are present, upload storage is reachable, WebSocket session registry is initialized, email worker can read SMTP config, MyPay webhook secret is configured, routing service is available or fallback mode is explicitly enabled, and background worker recovery has completed its startup sweep.

Liveness only proves the process is running. Readiness proves the platform can safely receive traffic.

### Backup and Restore Contract

Backups capture SQLite main database, WAL, SHM, upload assets required by referenced rows, schema version, settings manifest, application version, and checksum manifest. A backup is not considered valid until a restore verification job opens the restored database, checks migrations, counts critical tables, verifies WAL integrity, samples uploaded objects, and runs read-only smoke queries for active trips, subscriptions, payments, support tickets, and panic incidents.

Retention policy is environment-specific: local keeps developer-selected snapshots, staging keeps short rolling history, production keeps daily and weekly restore points according to policy. Backup jobs must never mutate production state during copy. Failed backup or failed restore verification creates an operator alert.

### Provider Assumption Register

| Provider/area | Assumption | Planning status | Risk response |
| --- | --- | --- | --- |
| MyPay auth | token endpoint accepts merchant credentials and returns bearer/access token | verify before implementation | block payment implementation if sandbox unavailable |
| MyPay payment create | hosted payment returns `token` and `payment_url` for LYD | verify before implementation | keep provider adapter isolated |
| MyPay webhooks | HMAC signature header and stable success payload are available | verify before implementation | treat as blocker for subscription activation |
| SMTP | host/port/user/password/encryption/from fields are sufficient | accepted with validation | admin settings test sends probe email |
| S3-compatible storage | presigned PUT/GET, object metadata, and delete lifecycle are available | accepted with adapter | storage adapter hides provider differences |
| OSRM/Valhalla | route distance, ETA, and encoded polyline can be produced under 5s | accepted with fallback | Haversine fallback flags low-confidence route |
| Mobile geolocation | Tauri 2 mobile permissions and plugin path support foreground/background behavior | verify on target OS | block production mobile release until device tests pass |
| SQLite WAL hosting | deployment volume preserves DB, WAL, and SHM files together | accepted with ops test | release gate requires restore proof |
| Libya phone networks | driver phone network labels cover Almadar and Libyana numbers, with support for primary and backup numbers | accepted as local operating rule | validation remains configurable if numbering policy changes |
| Direct trip settlement | trip fare settlement is direct between customer and driver through cash, bank/local transfer, or OnePay/direct transfer | accepted as product rule | app records confirmations and disputes only; no wallet/escrow/PSP custody |
| Direct P2P Settlement Console | admin console monitors real trip settlement, visibility consent, evidence, SLA, violation points, and subscription compensation | accepted as production-only rule | no simulation/demo/seed/fake controls; no wallet, payout, refund, withdrawal, or platform transfer actions |

Unverified provider assumptions are not hidden implementation tasks. They are explicit planning risks and must be either resolved before coding their slice or accepted by the planning exit gate with a mitigation.

### CI and Release Gates

Every pull request must eventually run shared contract schema checks, enum/FSM snapshot tests, backend unit and integration tests, migration drift checks, frontend type checks, reducer fixture tests, dashboard RBAC tests, and operational smoke checks for backup scripts. Release artifacts are produced only after validation passes for the same commit. Generated contracts and generated SeaORM entities must fail CI when they drift from their source plans.

### Incident Runbooks

| Incident | Detection | First action | Recovery proof |
| --- | --- | --- | --- |
| failed backup | backup job failure or missing manifest | stop release, alert operator, retry once | restore verification passes |
| failed restore verification | checksum or smoke query failure | quarantine backup set | next valid backup restored |
| stuck dispatch queue | trips in matching beyond timeout | run dispatch sweeper, inspect H3 state | stale trips resolved or requeued |
| MyPay webhook outage | pending payments exceed threshold | disable new checkout if needed, reconcile manually | provider transactions match local records |
| SMTP outage | email queue retries exceed threshold | pause non-critical email, alert support | queue drains after settings/provider fix |
| SQLite busy spikes | busy timeout metrics exceed threshold | inspect long transactions, checkpoint schedule | write latency returns under budget |
| GPS monitor degradation | stale driver heartbeat ratio high | notify fleet operators, verify WebSocket and mobile permissions | heartbeat freshness recovers |
| support SLA breach | ticket timers exceed threshold | escalate queue and assign owner | SLA state cleared or documented |
| active panic incident | `panic.activated` event | acknowledge, assign, keep live map pinned | incident resolved with audit trail |

### Planning-to-Implementation Exit Gate

Implementation starts only when these artifacts exist inside the current documentation set or generated contract output:

- shared OpenAPI specification with operation ids, auth, permissions, schemas, idempotency, audit, and errors;
- WebSocket discriminated unions with forbidden VoIP/WebRTC fields enforced;
- enum wire values and error catalog locked;
- FSM transition tables for all critical states;
- ERD, migration order, indexes, CHECK constraints, retention, rollback policy, and WAL discipline;
- transaction map for every direct-payment evidence, trip, dispatch, subscription, support, panic, settings, KYC, and subscription-compensation mutation;
- backend module, route, service, repository, and worker ownership map;
- customer, driver, and dashboard route/screen blueprints tied to contracts and recovery rules;
- dashboard permission matrix and operator workflow evidence map;
- local, staging, and production runbooks;
- provider assumption register with blockers clearly marked;
- MVP scope declaration and deferred-scope exclusions;
- test traceability matrix tying every MVP task to unit, integration, contract, E2E, or operational verification.
- proof that local operating rules are represented in contracts and tests: customer minimal registration, full driver profile/KYC approval before subscription, same-gender H3 matching, 30-second fare-hidden driver dispatch, dual pricing cards per vehicle type, two-step cash confirmation, customer abuse cash restriction, priority rematch after driver cancellation, and manual subscription-day/exemption compensation.
- proof that Direct P2P Settlement Console is production-only and contract-backed: driver credentials hidden before acceptance, visible after acceptance only, rider shared info gated by explicit consent, national ID/KYC documents blocked from driver view, no simulation/demo/seed/fake controls, no wallet/payout/refund/withdrawal/platform-transfer controls, dispute creation covered for denial/conflict/timeout, and admin decisions audited as behavior/violation/subscription-compensation records rather than money movement.

If an item is absent, the project remains in planning. If an item is intentionally deferred, the exit gate must name the risk, owner, mitigation, and the feature slice that is blocked or allowed to proceed.
