---
task_id: DASH-01
component: Admin Shell
priority: High
status: Todo
estimated_hours: 12
---
# DASH-01 - Build Dashboard Shell, RBAC, and Data Client Foundation

## Description
Create the Tauri React admin dashboard foundation with typed API clients, role-aware navigation, and permission-gated actions.

## Technical Specifications
- Stack: Tauri 2.x, React 18, TypeScript strict, Vite, fetch, native WebSocket, Recharts or D3.js for charts, CSV/PDF export support.
- Roles: analyst, support_agent, fleet_operator, super_admin, admin; permission bitmask total for admin/super_admin is 8191.
- Hide or disable mutating controls when permission is missing; backend remains authoritative with `ERR_INSUFFICIENT_PERMISSIONS`.
- All admin requests require elevated JWT and route-level permission mapping.

## Acceptance Criteria
```gherkin
Given an analyst opens the dashboard
When the UI renders
Then read-only analytics and exports are available while mutating controls are unavailable
```

---
task_id: DASH-02
component: Analytics
priority: High
status: Todo
estimated_hours: 14
---
# DASH-02 - Implement Analytics Pages and Exportable Reports

## Description
Build analytics views for platform revenue, trips, drivers, direct-payment confirmations, surge, subscriptions, disputes, and vehicle usage.

## Technical Specifications
- Endpoints: `/admin/analytics/revenue`, `/trips`, `/drivers`, `/direct-payments`, `/surge`, `/subscriptions`, `/subscription-revenue`, `/disputes`, `/vehicle-types-usage`.
- Filters: start_date, end_date, granularity day/hour/week/month, driver_id, H3 region prefix.
- TTLs: 60s for operational trip/driver metrics, 300s for financial/subscription/surge aggregates.
- Normalize user-facing financial labels to LYD where reporting fares and charges; subscription provider currency remains from backend response.

## Acceptance Criteria
```gherkin
Given an admin filters analytics by date range
When charts load
Then every chart uses the same filter window and export output matches the visible data
```

---
task_id: DASH-03
component: Settings
priority: High
status: Todo
estimated_hours: 14
---
# DASH-03 - Implement System Settings Catalog and Audit Trail

## Description
Create the dynamic settings management UI with validation, masked secrets, change reasons, and immutable audit viewing.

## Technical Specifications
- Settings include booking fee, surge max, driver accept timeout, rejection limits, break durations/limits, auto-offline hours, SMTP host/port/username/encrypted password/encryption/from address/from name, subscription prices, cash handshake timeouts, dispute threshold, subscription grace/refund settings, hysteresis defaults, KYC limits, exemption limits, and subscription compensation limits.
- Patch via `PATCH /api/v1/admin/settings/:key`; reason is required; min/max validation errors render inline.
- Encrypted values are masked in responses; never display raw secrets, and SMTP password changes refresh the worker cache via `settings.changed`.
- Show settings audit log from immutable table; subscribe to `settings.changed`.

## Acceptance Criteria
```gherkin
Given an admin changes `cash_handshake_driver_timeout_minutes`
When the save succeeds
Then the setting row updates, the audit log records old/new values, and other dashboard sessions receive `settings.changed`
```

---
task_id: DASH-04
component: Subscriptions
priority: High
status: Todo
estimated_hours: 16
---
# DASH-04 - Implement Subscription Analytics, Overrides, Cancellation, and Exemptions

## Description
Build subscription management surfaces for plan analytics, driver history, free overrides, forced cancellation, auto-renew changes, and waivers.

## Technical Specifications
- Summary cards: active, expired, pending_payment, cancelled, refunded; charts for plan distribution, revenue over time, expiry timeline, and MyPay reconciliation status.
- Actions: view history, grant override, force-cancel with subscription refund policy where MyPay/provider rules allow, toggle auto-renew, patch subscription prices, add manual subscription-day credit as compensation for proven customer abuse or operational harm.
- Exemption panel enforces no overlap, max duration default 365d, reason text required for admin_override, financial justification required, partial percentage range 1-100. Full exemptions for one or two months must be first-class presets with mandatory reason and audit trail.
- Exemptions override Go Online subscription guard; audit log includes financial impact.

## Acceptance Criteria
```gherkin
Given a driver has an active exemption
When an admin attempts to grant an overlapping exemption
Then the UI shows `ERR_EXEMPTION_ALREADY_ACTIVE` and creates no new waiver
```

---
task_id: DASH-05
component: Vehicle Types
priority: High
status: Todo
estimated_hours: 12
---
# DASH-05 - Implement Vehicle Type CRUD and Dual Gender Pricing Controls

## Description
Create the vehicle type settings page with editable active/inactive catalog, pricing, display data, and deactivation guards.

## Technical Specifications
- Use `GET/POST/PATCH/DELETE /api/v1/admin/vehicle-types`; delete is soft-deactivate.
- Form includes name key, English/Arabic names, icon, max passengers, sort order, and active flag. On save, the backend automatically creates two editable pricing cards for the vehicle type: male and female.
- Each pricing card exposes request base fare, distance rate per km, time interval minutes, time rate per interval, optional minimum fare, and surge flag. Time rate may be zero to make pricing distance-only after the fixed request fare.
- Validate both gender pricing cards exist before activation and all monetary fields are non-negative Decimal strings; show LYD for fare settings.
- If active trips reference the type, deactivation returns `ERR_ACTIVE_TRIPS_REFERENCED`.

## Acceptance Criteria
```gherkin
Given an admin submits a vehicle type without female pricing
When validation runs
Then the form blocks submission and identifies all missing female rate fields
```

---
task_id: DASH-06
component: Disputes and Customer Flags
priority: High
status: Todo
estimated_hours: 18
---
# DASH-06 - Implement Cash Dispute Management and Customer Flag Monitoring

## Description
Build admin dispute queue, detail review, assignment, resolution, customer flagging, and repeat-offender controls.

## Technical Specifications
- Endpoints: `GET /admin/disputes`, `GET /admin/disputes/:id`, assign, resolve, flag-customer; customer flagged list/detail/reactivate/restrict-cash/send-warning.
- Resolution actions: driver_favor marks the direct-payment claim as valid and may flag customer; customer_favor cancels or rejects the claim; dismiss closes with no violation. Admin resolution never transfers money, captures funds, refunds, or adjusts a wallet because the platform is not a financial intermediary.
- Customer rules: abusive cancellation or driver-favor cash dispute creates monitoring flags; 1 flag monitoring, 2 flags warning/cash risk, 3 flags auto-suspended or cash/local-transfer disabled, one flag decays after 6 clean months.
- If a customer cancels abusively after driver acceptance, the admin workflow can compensate the affected driver by adding free days to the active subscription instead of moving money through an internal wallet.
- SLA: admin review within `cash_handshake_dispute_timeout_hours` default 48.

## Acceptance Criteria
```gherkin
Given a customer reaches three driver-favor dispute flags
When the third flag is recorded
Then the dashboard shows auto-suspended status and cash payment disabled
```

---
task_id: DASH-07
component: KYC Review
priority: High
status: Todo
estimated_hours: 18
---
# DASH-07 - Implement KYC Document Review Pipeline

## Description
Create the admin KYC queue, document viewer, approve/reject controls, background-check status display, and final approval workflow.

## Technical Specifications
- Queue shows pending drivers, document progress, rejected counts, background_check_status, profile completeness, and vetting expiry.
- Viewer uses presigned S3 reads, rotate/zoom/download controls, expiry date edit where allowed, reason category/text on rejection.
- Required approval set: complete driver profile, age and phone network fields, 8 driver-uploaded docs approved plus background_check_status passed; final approval sets `registration_status=approved`, `is_verified=true`, and unlocks subscription checkout.
- WebSocket side effects: `driver.document_rejected`, `driver.kyc_status_changed`, `driver.approved`, `driver.document_reminder`; 3 same-doc rejections escalates via `ERR_DOCUMENT_REJECTED_LIMIT`.

## Acceptance Criteria
```gherkin
Given a driver has all required documents approved and background check passed
When an admin clicks final approval
Then the driver status becomes approved and the approval event is sent
```

---
task_id: DASH-08
component: Direct Payment Evidence and Financial Audit
priority: High
status: Todo
estimated_hours: 14
---
# DASH-08 - Implement Direct Payment Evidence and Financial Audit Grids

## Description
Build direct-payment evidence review, dispute-linked financial audit, subscription compensation visibility, and immutable adjustment audit. Do not build payout approval for trip fares.

## Technical Specifications
- Direct-payment evidence endpoints: list, detail, export; filters by status, driver, customer, method, dispute state, and date range.
- Direct P2P Settlement Console opens from any active, completed, pending-customer, pending-driver-confirmation, or disputed trip. It displays trip state, selected direct method, rider/driver confirmation state, driver receiving credentials visibility, rider info consent state, evidence timeline, dispute SLA state, violation points, and subscription compensation eligibility.
- The console is production-only. It must not contain simulation/demo actions, fake trip ending controls, fake bank transfer confirmation, seeded pre-selected demo trips, or operator-created payment outcomes.
- Admins can record subscription-day credit or exemption compensation with reason, but cannot approve trip-fare payouts, provider transfers, wallet refunds, or payable-balance deductions.
- Financial audit categories: subscription_compensation, promotional, bonus, correction, penalty; sources: exemption, subscription_override, manual_override, direct_payment_dispute.
- Direct earning math shows 100% driver fare under no-commission model and marks whether the rider/driver confirmed payment directly.

## Acceptance Criteria
```gherkin
Given a direct-payment dispute creates driver harm
When an admin grants subscription-day compensation
Then the subscription credit is visible and an immutable financial audit row records the reason
```

## Direct P2P Settlement Console Diagrams

```mermaid
sequenceDiagram
    autonumber
    actor Rider as Rider
    actor Driver as Driver
    participant Platform as Platform
    participant BankApp as Local Bank / OnePay
    participant Console as Direct P2P Settlement Console

    Rider->>Platform: Request trip with direct payment
    Platform->>Driver: Send gender-matched dispatch offer
    Driver->>Platform: Accept trip
    Platform->>Rider: Reveal driver receiving credentials after acceptance
    Rider->>Platform: Optional consent to share limited rider verification info
    Platform->>Driver: Reveal rider name, verified phone, profile photo, verification status
    Rider->>BankApp: Send direct cash/bank/OnePay payment outside platform custody
    Rider->>Platform: Answer "paid"
    Driver->>BankApp: Check direct receipt
    alt Driver confirms receipt
        Driver->>Platform: Answer "received"
        Platform->>Console: Mark direct settlement confirmed with 0% commission
    else Denial, conflict, or timeout
        Driver->>Platform: Deny receipt or file dispute
        Platform->>Console: Open SLA dispute and freeze settlement evidence
    end
```

```mermaid
graph TD
    A[Direct P2P dispute opened] --> B{Financial direct-payment conflict?}
    B -- Yes --> C[Freeze settlement evidence as disputed]
    B -- No --> D[Route as service quality support ticket]
    C --> E[Enter Control Room SLA queue]
    E --> F[Review trip, payment claims, visibility audit, and allowed evidence]
    F --> G{Admin decision}
    G -- Driver favor --> H[Confirm claim, add rider violation points]
    G -- Rider favor --> I[Reject claim, add driver warning or violation if needed]
    H --> J{Rider exceeded threshold?}
    J -- Yes --> K[Disable direct payment eligibility]
    J -- No --> L[Send compliance warning]
    H --> M{Driver harm proven?}
    M -- Yes --> N[Grant subscription-day credit or exemption]
    M -- No --> O[Close with audit only]
```

---
task_id: DASH-09
component: Driver Performance
priority: Medium
status: Todo
estimated_hours: 14
---
# DASH-09 - Implement Driver Performance Queue and Manual Controls

## Description
Create driver performance monitoring for low ratings, warnings, manual rating corrections, suspension, and audit history.

## Technical Specifications
- Data sources: `Driver.rating`, trip rating timestamps, `rating_adjustment_log`, `driver_warnings`.
- Actions: issue warning, adjust rating upward only with required reason, suspend for investigation, unsuspend early.
- Events: `driver.warning_issued`, `driver.rating_adjusted`, `driver.suspended`.
- Rating adjustment log is immutable and filterable by driver/admin/date.

## Acceptance Criteria
```gherkin
Given an admin manually adjusts a driver rating
When the action succeeds
Then the old rating, new rating, reason, admin id, and timestamp appear in the audit log
```

---
task_id: DASH-10
component: H3 Monitoring
priority: High
status: Todo
estimated_hours: 18
---
# DASH-10 - Implement Live Fleet Monitoring, H3 Map, and Geo-Queue Overrides

## Description
Build the real-time fleet map with H3 aggregate cells, heartbeat status, alerts, and manual queue controls.

## Technical Specifications
- Map uses H3 resolution 6 for aggregate visualization and surge zones only; backend matching queues remain H3 resolution 8.
- Subscribe to `monitor.h3_cell_status` every 15s, `monitor.driver_heartbeat` every 3s, `monitor.alert_new`, `monitor.fleet_summary`, `panic.activated`, and `panic.resolved`.
- Heartbeat indicators: green <30s GPS, amber 30-120s, red >120s excluded from matching, grey no location.
- Overrides: select H3 cell, view drivers sorted by `last_assigned_at ASC`, force offline, move to back by setting `last_assigned_at=NOW()`, record audit, and open linked panic incidents.

## Acceptance Criteria
```gherkin
Given an operator clicks a H3 cell
When the queue drawer opens
Then drivers are listed in queue order using `last_assigned_at ASC`
```

---
task_id: DASH-11
component: Chat Audit
priority: Medium
status: Todo
estimated_hours: 16
---
# DASH-11 - Implement Temporary Chat Transcript Audit Access

## Description
Add dispute-scoped admin access to encrypted chat transcripts; voice calls are cellular-only and have no dashboard VoIP metadata, listening, replay, or signalling surface.

## Technical Specifications
- Chat sessions are created at `driver_assigned` and destroyed/frozen at completed/cancelled; transcript content stored AES-256-GCM encrypted and served over TLS.
- Admin transcript access requires `MANAGE_DISPUTES + VIEW_TRIPS` and a dispute context; access is logged in `chat_audit_access`.
- The dashboard must not expose VoIP/WebRTC controls, call setup, TURN/STUN diagnostics, recordings, replay, or call metadata; assigned-trip apps handle calling by opening the mobile system dialer with the verified counterparty number.
- Closing viewer revokes access; re-access requires re-auth/session validation.

## Acceptance Criteria
```gherkin
Given an admin opens chat for a dispute
When the transcript loads
Then an audit access row is created and the UI provides no message sending or VoIP replay controls
```

---
task_id: DASH-12
component: Dashboard Tests
priority: Medium
status: Todo
estimated_hours: 16
---
# DASH-12 - Add Dashboard Permission, Contract, and Flow Tests

## Description
Cover admin permission gating, analytics filters, settings validation, KYC, disputes, direct-payment evidence, H3 overrides, and chat audit access.

## Technical Specifications
- Test role matrices for analyst, support_agent, fleet_operator, super_admin, admin across view and mutate controls.
- Test settings min/max, masked secret display, audit log insertion, SMTP cache refresh, subscription exemption validation, vehicle dual pricing, KYC approve/reject/final approval.
- Test dispute resolution effects, customer flag thresholds, subscription compensation audit, absence of trip-fare payout controls, H3 force-offline/move-to-back audit, support ticket workflows, panic incident triage, and chat no-dispute denial.
- Test that no dashboard route, schema fixture, or WebSocket fixture exposes VoIP/WebRTC controls or call metadata.
- Contract fixtures import shared admin schemas and WebSocket event types.

## Acceptance Criteria
```gherkin
Given dashboard tests run for each role
When permission-gated pages render
Then controls and API calls align with the documented RBAC matrix
```

---
task_id: DASH-13
component: Support and Emergency
priority: High
status: Todo
estimated_hours: 12
---
# DASH-13 - Build the Support Ticket Queue and Emergency Workspace

## Description
Add the admin workspace for support triage, emergency incident handling, assignment, response drafting, and resolution tracking.

## Technical Specifications
- Show ticket queues by status, priority, assignee, requester role, and linked trip or panic context.
- Provide assignment, escalate, resolve, reopen, and canned-response controls behind the correct permissions.
- Pin panic incidents on the same workspace with live coordinates and linked trip or driver context.
- Keep internal notes, SLA timers, and requester-visible messages clearly separated in the workspace.
- Reuse the same RBAC, audit logging, and filter language used across the rest of the dashboard.

## Acceptance Criteria
```gherkin
Given an operator opens the support workspace
When a ticket is selected
Then the queue, thread, assignment controls, emergency details, and SLA state are visible in one workflow
```

---
task_id: DASH-14
component: Dashboard Information Architecture Blueprint
priority: High
status: Todo
estimated_hours: 8
---
# DASH-14 - Finalize Admin Dashboard Route, Permission, and Data Blueprint

## Description
Complete the admin dashboard planning layer so every page, table, chart, action, permission, export, audit record, and realtime subscription is known before UI implementation.

## Technical Specifications
- Define dashboard routes for overview, analytics, trips, drivers, customers, KYC, disputes, direct-payment evidence, subscriptions, exemptions, vehicle types, promotions, support, emergency incidents, H3 monitor, settings, audit logs, chat audit, and admin users.
- For each route, define required permission bits, visible widgets, filters, API calls, WebSocket subscriptions, export formats, audit side effects, empty/error/loading states, and disabled-control behavior.
- Define role matrices for analyst, support_agent, fleet_operator, admin, and super_admin, including read-only versus mutating actions.
- Define shared filter language for date range, H3 prefix, driver, customer, status, vehicle type, payment method, and provider reconciliation state.
- Dashboard planning must explicitly exclude VoIP/WebRTC monitoring, call replay, call metadata, wallet operations, raw secrets, unmasked encrypted settings, and requester-hidden internal fields from requester-facing support views.

## Acceptance Criteria
```gherkin
Given a dashboard route is selected for implementation
When the route blueprint is reviewed
Then its permissions, widgets, APIs, subscriptions, exports, audits, and forbidden surfaces are already defined
```

---
task_id: DASH-15
component: Dashboard Operator Workflow Map
priority: Medium
status: Todo
estimated_hours: 8
---
# DASH-15 - Define Admin Operator Workflows and Decision Paths

## Description
Create implementation-ready workflows for the high-risk operator paths so dashboard behavior is auditable and consistent.

## Technical Specifications
- Map workflows for KYC review, dispute assignment/resolution, customer restriction/reactivation, subscription compensation, subscription override/cancellation, exemption grant, vehicle type change/deactivation, promotion creation, H3 force-offline/move-to-back, settings patch, support assignment/resolution, panic incident acknowledgement/resolution, chat transcript audit access, and analytics export.
- Each workflow must identify required permission, reviewed evidence, required reason fields, backend transaction, emitted event, audit record, notification side effect, and rollback or correction path.
- Define escalation thresholds for repeat customer disputes, driver rejection penalties, stale GPS, unresolved panic incidents, support SLA breach, direct-payment confirmation mismatch, and MyPay subscription reconciliation mismatch.

## Acceptance Criteria
```gherkin
Given an admin performs a high-risk action
When the operator workflow map is followed
Then the action is permission-gated, evidence-backed, reasoned, audited, and reflected in the correct client events
```

## Admin Dashboard Planning Blueprint

The dashboard is an operational console, not a marketing site. Its planning favors dense information, fast filtering, predictable workflows, explicit permissions, and immutable audit trails. The backend remains authoritative for every mutating action; the UI only hides, disables, or explains unavailable actions.

### Permission Model

| Role | Default capability |
| --- | --- |
| `analyst` | read analytics, export reports where allowed, no mutations |
| `support_agent` | support tickets, requester-visible replies, dispute context read when assigned |
| `fleet_operator` | H3 monitor, driver operational controls, panic incident triage, no financial approval |
| `admin` | broad management permissions except super-admin-only user/security settings |
| `super_admin` | all permission bits, admin user management, secret-setting rotation |

Permission constants are fixed by shared contracts: `VIEW_ANALYTICS`, `EXPORT_REPORTS`, `MANAGE_CUSTOMERS`, `MANAGE_DRIVERS`, `VERIFY_DRIVERS`, `MANAGE_SETTINGS`, `MANAGE_DISPUTES`, `MANAGE_VEHICLE_TYPES`, `MANAGE_EXEMPTIONS`, `MANAGE_PROMOTIONS`, `MANAGE_SUPPORT`, and `MANAGE_EMERGENCIES`.

### Dashboard Route Blueprint

| Route | Permission | Widgets and data | Actions | Realtime |
| --- | --- | --- | --- | --- |
| `/overview` | `VIEW_ANALYTICS` | fleet summary, active trips, revenue snapshot, support SLA, panic status | export if allowed | `monitor.metrics`, `monitor.alert_new`, `panic.*` |
| `/analytics` | `VIEW_ANALYTICS` | revenue, trips, drivers, direct-payment confirmations, surge, subscriptions, disputes, vehicle usage | CSV/PDF export | optional `settings.changed` |
| `/trips` | `VIEW_ANALYTICS` or support context | trip grid/detail, route, payment, dispute links | support ticket link, safe read | `trip.status_changed` filtered |
| `/drivers` | `MANAGE_DRIVERS` read or mutate by role | profile, status, KYC, queue, subscription, earnings summary | force offline, move to back, warning | `driver.*`, `monitor.driver_heartbeat` |
| `/customers` | `MANAGE_CUSTOMERS` | profile, trip history, dispute flags, cash restriction | block, restrict cash, reactivate, warn | support/dispute events |
| `/kyc` | `VERIFY_DRIVERS` | review queue, document viewer, background check, rejection history | approve/reject/final approval | `driver.kyc_status_changed` |
| `/disputes` | `MANAGE_DISPUTES` | queue, evidence, direct-payment state, customer flags, chat access link, no-intermediary notice | assign, resolve, flag customer | `payment.disputed`, `dispute.status_changed` |
| `/direct-payments` | `MANAGE_DISPUTES` | direct-payment confirmations, disputes, selected method, evidence timeline, production Direct P2P Settlement Console, financial audit | export, open dispute, credit subscription days when justified | payment/dispute/direct_p2p events |
| `/subscriptions` | `MANAGE_EXEMPTIONS` or analytics read | active/expired/pending, MyPay reconciliation, expiry timeline, manual day-credit ledger | override, cancel, auto-renew, exemption, add compensation days | `driver.subscription_*`, `driver.subscription_days_credited` |
| `/vehicle-types` | `MANAGE_VEHICLE_TYPES` | catalog, max passengers, generated male/female pricing cards, activation state | create category, patch pricing cards, soft deactivate | `settings.changed` |
| `/promotions` | `MANAGE_PROMOTIONS` | discount calendar, active overlaps, vehicle scope | create, disable, expire | promotion/settings events |
| `/support` | `MANAGE_SUPPORT` | ticket queues, thread, assignment, internal notes, SLA | assign, reply, resolve, reopen | `support.ticket_*`, panic link |
| `/emergency` | `MANAGE_EMERGENCIES` | active panic map, incident queue, trip/driver context | acknowledge, assign, escalate, resolve | `panic.activated`, `panic.resolved` |
| `/h3-monitor` | `MANAGE_DRIVERS` | H3 resolution 6 map, resolution 8 drilldown, queue order | force offline, move to back | `monitor.h3_cell_status`, `monitor.driver_heartbeat` |
| `/settings` | `MANAGE_SETTINGS` | typed settings, masked secrets, validation, audit | patch with reason, rotate secrets | `settings.changed` |
| `/audit-logs` | role-specific audit read | settings, financial, admin, support, chat access | export if allowed | none |
| `/chat-audit` | `MANAGE_DISPUTES` plus context | dispute-scoped transcript viewer | view only, no send | access logged |
| `/admin-users` | `super_admin` | admin accounts, roles, permission bitmask | invite, disable, permission update | none |

Every route defines loading, empty, validation error, permission denied, stale data, and export failure states. Disabled controls include a reason tied to permission, state, or backend guard; they never silently disappear when the user needs to understand why an action is unavailable.

### Operator Workflow Map

| Workflow | Evidence required | Required reason | Transaction | Audit and events |
| --- | --- | --- | --- | --- |
| KYC approve/reject/final | complete driver profile, age, phone network fields, document image/PDF, doc type, expiry, background status | rejection category/text for reject; final approval note optional | driver KYC conditional update; subscription checkout unlocks only after final approval | KYC audit, `driver.document_rejected` or `driver.approved` |
| dispute resolution | direct-payment timeline, trip route, driver/customer statements, dispute flags, cancellation history | resolution reason required | dispute/payment/customer flag update without money custody | dispute audit, payment event, customer restriction event if any |
| subscription compensation | direct-payment dispute evidence, driver harm, customer violation history | compensation reason required | subscription-day credit plus financial audit | `driver.subscription_days_credited` |
| Direct P2P console review | selected real trip, direct method, visibility audit, rider consent, payment answers, dispute SLA | resolution or violation reason when mutating | no-custody console read plus optional dispute/violation/subscription-credit transaction | `direct_p2p.console_updated`, `direct_p2p.violation_points_changed` |
| exemption grant | driver subscription state, financial justification, date range | financial justification required | exemption insert with overlap guard | financial audit, eligibility refresh |
| subscription day credit | active subscription, linked abusive cancellation or operational harm evidence | compensation reason required | subscription end date extension plus immutable credit ledger | financial audit, `driver.subscription_days_credited` |
| subscription override/cancel | payment history, MyPay state, driver context | override/cancel reason | subscription conditional update | subscription audit, driver event |
| vehicle price change | current category, max passengers, male/female pricing cards, active trip impact | change reason | vehicle type or pricing-card patch and settings/cache invalidation | settings/catalog audit |
| promotion create | vehicle scope, date window, overlap check | campaign reason | promotion insert | promotion audit, estimate cache refresh |
| H3 force offline/move back | driver heartbeat, cell, queue position, active trip absence | operational reason | queue marker/driver status update | admin audit, monitor event |
| settings patch | current value, min/max, dependency impact | reason required | setting version compare update | settings audit, `settings.changed` |
| support resolve/reopen | requester thread, internal notes, SLA status | resolution/reopen reason | ticket state update | support audit, requester event |
| panic resolve | incident timeline, latest location, linked trip, operator notes | resolution reason | panic status update | panic audit, `panic.resolved` |
| chat transcript access | active dispute context, permission check | access reason | append access audit | no transcript mutation |
| analytics export | filters, visible data snapshot | export reason when policy requires | no domain mutation | export audit if enabled |

### Dashboard Filter Language

All grid and analytics pages use the same filter vocabulary: `start_date`, `end_date`, `granularity`, `driver_id`, `customer_id`, `trip_id`, `status`, `vehicle_type_id`, `payment_method`, `h3_prefix`, `provider_status`, `assignee_id`, `priority`, and `search`. Dates are ISO 8601 UTC in API requests and localized only at display time. Export output must match the visible filter window and permission scope.

### Forbidden Dashboard Surfaces

The dashboard must not include wallet operations, trip-fare PSP reconciliation, platform-held trip funds, raw provider credentials, unmasked encrypted settings, password hashes, chat encryption keys, requester-hidden internal notes in requester projections, VoIP/WebRTC monitoring, TURN/STUN diagnostics, call replay, call recording, or call metadata. Any future feature asking for these surfaces must first amend the shared contract forbidden-field list and pass a privacy/security review.

Admin dispute and monitoring surfaces must show the direct-payment policy: trip commission is 0%, rider and driver settle directly, and the administration role is behavioral oversight, violation tracking, support investigation, and driver-community protection. Production consoles must not include labels or controls containing `simulate`, `simulation`, `demo`, `seed`, `fake transfer`, or equivalent behavior.
