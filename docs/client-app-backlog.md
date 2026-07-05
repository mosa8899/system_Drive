---
task_id: CLIN-01
component: Client App Foundation
priority: High
status: Todo
estimated_hours: 10
---
# CLIN-01 - Build Tauri React Client App Shell and State Machine

## Description
Create the customer app foundation with auth, typed API clients, WebSocket lifecycle, local persistence, and ride state management.

## Technical Specifications
- Stack: Tauri 2.x, React 18, TypeScript strict, Vite, fetch/tauri-http, native WebSocket, Leaflet or MapLibre GL, desktop `navigator.geolocation`, and production mobile `tauri-plugin-geolocation`.
- Use React Context + `useReducer` for states: idle, selecting, estimating, matching, driver_assigned, arrived, in_progress, completed, awaiting_cash_confirm, disputed, cancelled, rated.
- Persist JWT and active trip recovery metadata; no multi-account support, new login overwrites token.
- Restore active trip via `GET /api/v1/customer/trips/active` on app launch.

## Acceptance Criteria
```gherkin
Given the customer app relaunches after force-close
When an active trip exists
Then the app restores the correct ride screen from backend state
```

---
task_id: CLIN-02
component: Auth
priority: High
status: Todo
estimated_hours: 8
---
# CLIN-02 - Implement Customer Registration, Login, and Network Failure Recovery

## Description
Build customer registration and login forms with schema-driven validation and retry-safe network handling.

## Technical Specifications
- Registration posts only email, password, password_confirmation, phone, and mandatory gender; render field-level `ERR_VALIDATION_FAILED`. Full name is optional profile data after signup and must not block registration.
- Inline conflict errors: `ERR_AUTH_EMAIL_EXISTS`, `ERR_AUTH_PHONE_EXISTS`; invalid credentials show safe generic message.
- Network timeout over 10s keeps form data, shows retry, and prevents duplicate submissions.
- Store JWT after success and open WebSocket only after authenticated app state is ready.

## Acceptance Criteria
```gherkin
Given registration fails because the email exists
When the backend returns `ERR_AUTH_EMAIL_EXISTS`
Then only the email field shows the conflict and all other entered values remain
```

---
task_id: CLIN-03
component: Emergency Actions
priority: Medium
status: Todo
estimated_hours: 10
---
# CLIN-03 - Implement Emergency Panic Button and Support Entry Points

## Description
Create panic access from active trip screens, raise emergency incidents, and route the customer into support without wallet surfaces.

## Technical Specifications
- Surface a large panic button on assigned, arrived, and in-progress trip screens, confirm before activation, and emit `panic.activated` with trip and location context.
- Show incident state, resolution updates, and a support-ticket entry action that opens the ticket composer or ticket detail screen.
- Keep the action unavailable outside an active trip and make it visually distinct from normal booking controls.
- Do not render wallet, top-up, or stored card surfaces in the customer app.

## Acceptance Criteria
```gherkin
Given a customer is on an active trip screen
When they activate the panic button
Then an emergency incident opens and the support entry point remains available
```

---
task_id: CLIN-04
component: Booking and Pricing
priority: High
status: Todo
estimated_hours: 16
---
# CLIN-04 - Implement Map Booking, Vehicle Selector, and Gender-Aware Estimate

## Description
Build pickup/dropoff selection, active vehicle type selector, and server-authoritative fare estimate refresh.

## Technical Specifications
- Fetch `GET /api/v1/vehicle-types`, cache for 300s, sort by `sort_order`, default to first active type.
- Estimate uses `POST /api/v1/customer/estimate` with `pickup_location`, `dropoff_location`, `vehicle_type_id`, and customer gender. The UI must explain availability in operational terms without offering cross-gender matching.
- Display male/female-aware rate results from server; use LYD; re-fetch estimate if older than 2 minutes or vehicle type changes.
- Show promotional discount breakdowns in LYD when a promo is active so the customer sees the pre-discount and discounted totals.
- Disable request button when no active vehicle types, missing dropoff, invalid coordinates, or active trip exists.

## Acceptance Criteria
```gherkin
Given the customer changes vehicle type after receiving an estimate
When they continue booking
Then the app re-fetches the estimate before creating the trip
```

---
task_id: CLIN-05
component: Trip Request
priority: High
status: Todo
estimated_hours: 14
---
# CLIN-05 - Implement Trip Creation, Matching, Cancellation, and No-Driver Paths

## Description
Create the trip request flow from booking confirmation through matching, retries, and cancellation rules.

## Technical Specifications
- Create trips with `POST /api/v1/customer/trips`; handle `ERR_TRIP_ALREADY_ACTIVE`, `ERR_TRIP_TOO_SHORT`, and validation errors.
- Matching screen uses WebSocket `trip.status_changed`; default matching timeout 30s, amber text at 25s, no-driver modal at 30s.
- Customer can cancel during matching via WebSocket `trip.cancel`; after driver assigned, show fee/abuse warning and use server result. Repeat abusive cancellation may disable cash/local-transfer eligibility.
- Driver cancellation or vehicle breakdown after assignment returns the customer to matching with backend-provided priority rematch state inside the same gender matching rule.

## Acceptance Criteria
```gherkin
Given no driver accepts within the matching timeout
When the backend cancels with no drivers available
Then the app shows retry and change-vehicle-type actions without creating another active trip
```

---
task_id: CLIN-06
component: Live Tracking
priority: High
status: Todo
estimated_hours: 14
---
# CLIN-06 - Implement Driver Tracking, ETA, Arrival, and Customer Location Relay

## Description
Build live ride tracking from driver match through arrival and in-progress ride updates.

## Technical Specifications
- Subscribe to `driver.matched`, `driver.location`, `driver.arrived`, `trip.status_changed`, and `trip.eta`.
- Driver marker updates every 3s and interpolates over 1s; ETA refreshes every 30s.
- Desktop Dev Mode reads customer coordinates from browser `navigator.geolocation` or an app simulator; Tauri Mobile 2.x Production uses `tauri-plugin-geolocation` with required foreground/background permissions and a wake lock while assigned/arrived screens require live pickup coordination.
- Customer location relay uses `POST /api/v1/customer/location` only during `driver_assigned` or `arrived`; privacy guard blocks `in_progress`.
- When a driver is assigned and active tracking/HUD screens open, show the verified driver phone number and a Call button that invokes the mobile system dialer with that number; no in-app VoIP/WebRTC call surface is permitted.
- Subscribe to `panic.activated` and `panic.resolved` so the emergency state pins the live UI and keeps support access visible.
- GPS failure over 15s shows recovery UI while preserving trip state.

## Acceptance Criteria
```gherkin
Given a customer sends location during an in-progress trip
When the backend applies the privacy guard
Then the app handles `ERR_TRACKING_PRIVACY_GUARD` without disrupting trip tracking
```

---
task_id: CLIN-07
component: Cash Handshake
priority: High
status: Todo
estimated_hours: 14
---
# CLIN-07 - Implement Fare Summary, Cash Mark-Paid, Confirmation, and Dispute Notice

## Description
Create the completed-trip payment flow for cash and verified local transfer outcomes.

## Technical Specifications
- Completed direct-payment flow uses backend confirmation only; there is no card, wallet, escrow, or platform checkout in the app.
- Show a highlighted explanatory card in the rider payment panel: the platform is not a financial intermediary, trip commission is 0%, the platform does not hold funds, and payment is made directly between rider and driver by their chosen direct method: cash, bank/local transfer, or OnePay/direct transfer.
- After driver acceptance, show the driver's direct receiving credentials to the rider: driver full name, profile photo, vehicle summary, verified phone, IBAN/RIB, OnePay direct-transfer id, bank name, and branch. These fields must not render before the trip reaches `driver_assigned`.
- Provide an explicit per-trip consent toggle for sharing rider verification info with the driver. When enabled, the driver may see rider full name, verified phone, profile photo if present, and identity verification status only. The UI must state that national ID number, ID images, and KYC documents are never shared with the driver.
- Cash completed state shows final fare summary and prompts the customer in Arabic/local copy equivalent to "هل قمت بالدفع؟"; a yes/no answer calls `POST /customer/trips/:id/payment/customer-answer`.
- If the customer answers yes, show waiting-for-driver-receipt state and handle `payment.confirmed` or `payment.disputed`. If the customer answers no, immediately show dispute/support tracking because the transaction is frozen for admin review.
- Duplicate answers and invalid states map to `ERR_ALREADY_MARKED_PAID`, `ERR_PAYMENT_DENIED_OPENED_DISPUTE`, or `ERR_CASH_HANDSHAKE_INVALID_STATE`.

## Acceptance Criteria
```gherkin
Given a cash trip is completed
When the customer answers "paid"
Then the app enters waiting-for-driver state until driver confirmation or dispute event arrives
```

---
task_id: CLIN-08
component: Receipts and Ratings
priority: Medium
status: Todo
estimated_hours: 10
---
# CLIN-08 - Implement Receipts, Ratings, and Post-Trip State

## Description
Create customer receipt, rating, and share-ready post-trip surfaces.

## Technical Specifications
- Receipt uses `PaymentReceipt` with commission fixed at 0%; show fare, booking fee, cancellation fee, promotional discounts or manual adjustments, selected direct payment method, and LYD totals without implying the platform collected money.
- Rating calls `POST /customer/trips/:id/rate`; after both ratings or 24h auto-close backend may move trip to `rated`.
- Support completed, cancelled, disputed, and rated terminal UI states.
- Do not let rating submission mutate payment state.

## Acceptance Criteria
```gherkin
Given a payment is confirmed
When the receipt is displayed
Then the customer sees LYD totals and can rate the driver without reopening payment processing
```

---
task_id: CLIN-09
component: Dispute Tracking
priority: Medium
status: Todo
estimated_hours: 8
---
# CLIN-09 - Implement Customer Dispute Notice and Support Tracking

## Description
Provide customer-facing dispute awareness when a driver contests a cash payment.

## Technical Specifications
- On `payment.disputed`, show dispute ticket id, amount, driver name, and expected review within 48 hours.
- "Track Dispute" opens dispute tracking view or support route backed by the available customer dispute endpoint/polling contract.
- Customer flag restrictions may disable cash/local-transfer payment for repeat disputes or abusive cancellations; app must switch to support-only recovery mode when signaled and must not offer wallet fallback.
- Do not expose admin-only notes or encrypted chat transcript in customer UI.

## Acceptance Criteria
```gherkin
Given a driver disputes a customer cash payment
When the dispute event arrives
Then the customer sees the ticket id, review timeline, and support action
```

---
task_id: CLIN-10
component: WebSocket Recovery
priority: High
status: Todo
estimated_hours: 12
---
# CLIN-10 - Implement WebSocket Reconnection and Server-Authoritative Sync

## Description
Ensure the client app tolerates disconnects during matching, assigned, in-progress, and payment states.

## Technical Specifications
- On close, show reconnecting UI, preserve local trip state, and resubscribe by active trip id after reconnect.
- On reconnect, server `trip.status_changed` becomes authoritative; payment processing is never client-authoritative.
- If app closed during in_progress, restore from `GET /customer/trips/active`; if no active trip, return to idle.
- Prevent duplicate trip creation while reconnecting after a create request.

## Acceptance Criteria
```gherkin
Given WebSocket disconnects mid-trip
When the connection returns
Then the app syncs from backend trip status and resumes only valid subscriptions
```

---
task_id: CLIN-11
component: Client App Tests
priority: Medium
status: Todo
estimated_hours: 14
---
# CLIN-11 - Add Client App Flow, State, and Contract Tests

## Description
Cover customer state reducers, booking flows, payment handshake, WebSocket recovery, and form validation.

## Technical Specifications
- Test registration conflicts, estimate expiry refresh, vehicle selector no-active-types, duplicate active trip, cancellation states, GPS failure, WebSocket disconnect, active trip restore.
- Test customer paid yes/no answers, duplicate payment answer error, driver denial dispute event, promo discount rendering, cash-disabled customer booking guard, priority rematch after driver cancellation, and panic/support recovery flows.
- Test Desktop Dev Mode GPS provider selection, Tauri Mobile production geolocation/wake-lock activation during active pickup coordination, and system dialer handoff with verified driver phone after assignment.
- Validate TypeScript strict with no `any`; contract fixtures import shared DTOs and events.
- Include smoke test that the app renders authenticated and unauthenticated roots.

## Acceptance Criteria
```gherkin
Given the customer app test suite runs
When cash, booking, and reconnect scenarios execute
Then UI state follows backend-authoritative contracts without duplicate trips or payments
```

---
task_id: CLIN-12
component: Support and Emergency
priority: Medium
status: Todo
estimated_hours: 10
---
# CLIN-12 - Implement Customer Support Ticket Screens and Emergency History

## Description
Add the customer-facing support ticket center and emergency history surfaces so incidents can be followed after activation.

## Technical Specifications
- Provide a ticket list, ticket detail view, new ticket composer, and reply thread for authenticated customers.
- Surface panic incident history with timestamps, status, and links back to the trip that created the incident.
- Keep support and emergency actions available from the active trip, receipt, and dispute areas without reopening payment flow.
- Hide internal-only notes, admin assignments, and private escalation metadata from the customer UI.

## Acceptance Criteria
```gherkin
Given a customer has an open support ticket or panic incident
When they open the support center
Then they can review the thread, see the incident history, and create follow-up messages without leaving the app
```

---
task_id: CLIN-13
component: Customer Route and Screen Blueprint
priority: High
status: Todo
estimated_hours: 8
---
# CLIN-13 - Finalize Customer App Route Map and Screen-State Contracts

## Description
Complete the customer app planning layer so every visible screen is tied to a backend contract, reducer state, recovery rule, and allowed user action before implementation begins.

## Technical Specifications
- Define routes/screens for unauthenticated auth, idle map booking, pickup/dropoff selection, estimate review, matching, driver assigned, driver arrived, in progress, completed fare summary, awaiting driver confirmation, payment disputed, receipt/rating, trip history, support ticket list/detail/composer, panic incident history, settings, and offline/reconnect overlays.
- Each screen must define required DTOs, API calls, WebSocket subscriptions, reducer state, loading/empty/error states, retry behavior, and terminal-state exit.
- Define navigation guards for active trip restoration, no active vehicle types, expired estimate, network timeout, GPS unavailable, duplicate booking prevention, and panic/support context preservation.
- UI planning must explicitly exclude wallet, top-up, stored card, VoIP, WebRTC, and admin-only dispute metadata surfaces.

## Acceptance Criteria
```gherkin
Given a customer app route is selected for implementation
When the route blueprint is reviewed
Then its backend contracts, reducer state, WebSocket subscriptions, recovery behavior, and forbidden surfaces are already defined
```

---
task_id: CLIN-14
component: Customer UX Flow Acceptance Map
priority: Medium
status: Todo
estimated_hours: 6
---
# CLIN-14 - Define End-to-End Customer Journey Flows

## Description
Create implementation-ready customer journey maps that connect screens, contracts, and failure recovery for the core product.

## Technical Specifications
- Map flows for registration/login, first booking, estimate refresh, no-driver retry, assigned-driver tracking, arrival, in-progress privacy guard, completed cash handoff, dispute tracking, receipt/rating, active trip restore, support ticket follow-up, and panic activation.
- Each flow must identify primary success path, recoverable failure path, non-recoverable terminal path, and analytics/audit events.
- Define exact UI copy intent for safety-critical states without requiring final visual design.

## Acceptance Criteria
```gherkin
Given a customer journey is implemented
When QA follows the flow map
Then every expected screen, command, event, recovery path, and terminal state can be verified against shared contracts
```

## Customer App Planning Blueprint

The customer app is a backend-authoritative Tauri React surface. React state may optimistically lock buttons and preserve form input, but it must not create authoritative trip, payment, dispute, or panic state. Every route below consumes shared DTOs and error codes from `shared-contracts-backlog.md`.

### Customer Route and Screen Map

| Route/screen | Reducer state | APIs | WebSocket events | Guards and exits |
| --- | --- | --- | --- | --- |
| `/auth` login/register | `unauthenticated`, `submitting`, `auth_error` | `auth.registerCustomer`, `auth.login` | none | successful auth opens WebSocket and restores active trip |
| `/` idle map | `idle`, `selecting_pickup`, `selecting_dropoff` | `catalog.listVehicleTypes`, `customer.getActiveTrip` | `settings.changed` optional refresh | active trip redirects to live state; no vehicle types disables booking |
| `/estimate` | `estimating`, `estimate_ready`, `estimate_expired`, `estimate_error` | `customer.estimateTrip` | none | estimate older than 2m forces refresh before create |
| `/matching/:tripId` | `matching`, `no_driver`, `priority_rematch`, `cancelling` | `customer.createTrip`, `customer.cancelTrip` | `trip.status_changed`, `dispatch.trip_assigned`, `trip.cancelled` | no duplicate create while pending; no-driver respects same-gender availability; driver cancellation may return with priority rematch |
| `/trip/:tripId/assigned` | `driver_assigned` | `customer.getActiveTrip`, `customer.createPanic` | `driver.location`, `driver.arrived`, `trip.eta`, `direct_p2p.driver_credentials_visible`, `panic.activated` | show verified phone, system dialer, and direct receiving credentials only after acceptance |
| `/trip/:tripId/arrived` | `arrived` | `customer.getActiveTrip`, `customer.createPanic` | `trip.status_changed`, `driver.location`, `panic.*` | customer location relay allowed; privacy guard before in_progress |
| `/trip/:tripId/in-progress` | `in_progress` | `customer.getActiveTrip`, `customer.createPanic` | `trip.status_changed`, `driver.location`, `trip.eta`, `panic.*` | customer location relay blocked by design |
| `/trip/:tripId/payment` | `completed`, `awaiting_customer_answer`, `awaiting_driver_receipt`, `disputed` | `customer.answerPaymentMade`, `customer.getActiveTrip` | `payment.awaiting_customer_answer`, `payment.awaiting_driver_confirmation`, `payment.confirmed`, `payment.disputed`, `direct_p2p.driver_credentials_visible`, `direct_p2p.rider_info_consent_changed` | duplicate answer maps to stable error; no auto-confirm path |
| `/trip/:tripId/receipt` | `receipt`, `rating`, `rated` | `customer.rateTrip`, trip history read | `trip.status_changed` | rating never mutates payment |
| `/support` | `support_list`, `support_empty`, `support_error` | support ticket list/create | `support.ticket_created`, `support.ticket_updated` | hidden internal notes |
| `/support/:ticketId` | `support_detail`, `replying` | support detail/reply | `support.ticket_updated` | closed ticket disables reply unless reopened |
| `/panic` | `panic_history` | panic incident history | `panic.resolved` | active incident pins entry from trip screens |
| `/settings` | `settings` | profile/session endpoints | none | logout clears JWT and active trip metadata |
| global offline overlay | `reconnecting`, `syncing`, `server_authoritative` | `customer.getActiveTrip` | reconnect resubscribe | backend state wins on reconnect |

### Customer Reducer Contract

The reducer accepts only events generated from the FSM matrix: `AUTH_READY`, `ACTIVE_TRIP_RESTORED`, `VEHICLE_TYPES_LOADED`, `ESTIMATE_READY`, `TRIP_CREATE_PENDING`, `TRIP_STATUS_CHANGED`, `DRIVER_LOCATION_RECEIVED`, `PAYMENT_EVENT_RECEIVED`, `DIRECT_P2P_CREDENTIALS_VISIBLE`, `RIDER_INFO_CONSENT_CHANGED`, `CUSTOMER_CASH_RESTRICTED`, `PRIORITY_REMATCH_GRANTED`, `PANIC_EVENT_RECEIVED`, `SUPPORT_EVENT_RECEIVED`, `WS_DISCONNECTED`, `WS_RECONNECTED`, and `SERVER_SYNCED`. Any event that does not match the current state is ignored after recording a diagnostic counter; it must not crash the app or create a new local state branch.

### Recovery and Failure Rules

Network timeout after 10 seconds preserves forms and shows retry. WebSocket disconnect preserves the active trip view and prevents duplicate trip create, payment answer, cancel, panic, or support submit commands until either the original request resolves or active-trip sync completes. A force-close during matching, assigned, arrived, in-progress, completed, or awaiting confirmation restores from `customer.getActiveTrip`; if the backend returns none, the app exits to idle with a terminal receipt/history option when available.

### Customer Journey Acceptance Map

| Journey | Success path | Recoverable failures | Terminal failures |
| --- | --- | --- | --- |
| registration/login | submit email, password/confirmation, phone, and gender, receive JWT, open WebSocket, restore active trip | duplicate email/phone, timeout, invalid credentials | account disabled or rate limited beyond retry window |
| first booking | choose pickup/dropoff, load vehicle types, estimate with customer gender, create trip, enter matching | expired estimate, no same-gender drivers, no active vehicles, GPS unavailable, network retry | `ERR_TRIP_TOO_SHORT`, account blocked, cash disabled when no alternative is allowed |
| matching | receive assignment before timeout | no-driver retry, customer cancel, WebSocket reconnect | backend cancelled trip |
| assigned/arrived tracking | receive driver location and ETA, call system dialer if needed | stale GPS banner, reconnect sync | driver cancels and backend returns matching/cancelled |
| in-progress | track backend trip status and ETA only | driver GPS loss, panic activation, support entry | trip cancelled by backend authority |
| completed direct payment handoff | show no-intermediary/0% commission card, show driver receiving credentials, optionally share rider info by consent, show fare, ask "هل قمت بالدفع؟", wait for driver "هل استلمت القيمة؟" answer | duplicate tap, reconnect, driver timeout creates dispute | denial or conflict freezes transaction and opens support/dispute state |
| receipt/rating | display fare breakdown and submit rating | rating timeout or duplicate ignored | rating closed by backend |
| support/panic | create ticket or incident, follow updates | reconnect and retry with idempotency key | active panic already exists; route to existing incident |

Customer UI copy must be short and action-oriented for safety-critical states. Panic confirmation must avoid accidental activation but must not bury the action. Payment dispute copy must state ticket id, expected review window, and next support action without exposing admin-only notes.
