---
task_id: DRIV-01
component: Driver App Foundation
priority: High
status: Todo
estimated_hours: 10
---
# DRIV-01 - Build Tauri React Driver App Shell and State Machines

## Description
Create the driver app foundation with typed API clients, WebSocket client, auth persistence, and driver/trip/payment state reducers.

## Technical Specifications
- Stack: Tauri 2.x, React 18, TypeScript strict, Vite, native WebSocket, fetch/tauri-http, IndexedDB via idb-keyval, Leaflet/react-leaflet.
- Use React Context + `useReducer` + refs for driver status FSM, trip execution FSM, cash handshake FSM, subscription state, and geo-queue awareness.
- Persist JWT securely; opt-out clears WebSocket, GPS watch, IndexedDB GPS cache, active trip state, and H3 cell.
- Desktop Dev Mode uses browser `navigator.geolocation` or the built-in movement simulator; Tauri Mobile 2.x Production uses the official `tauri-plugin-geolocation` path with mobile location permissions.
- Enforce UI constraints: 56x56 touch targets, 16px body minimum, 20px buttons, WCAG AA, driver HUD comprehension under 1.5s.

## Acceptance Criteria
```gherkin
Given the driver app starts with a valid token
When it initializes
Then it restores auth, opens typed API clients, and subscribes only to driver-relevant WebSocket events
```

---
task_id: DRIV-02
component: KYC
priority: High
status: Todo
estimated_hours: 20
---
# DRIV-02 - Implement Driver KYC Capture, Upload, Review, and Reupload

## Description
Build the multi-screen driver onboarding flow with 8 required document captures and reupload handling.

## Technical Specifications
- Screens: identity, contact networks, vehicle info, document capture, review/submit, pending review, rejected-doc reupload, final approval state.
- Identity/contact capture requires full name, age, gender, primary phone, backup phone, and Libyan network label for each number (`almadar`, `libyana`, or both where applicable).
- Required driver-uploaded docs: license_front, license_back, vehicle_registration, insurance, id_front, id_back, selfie, profile_photo; max 10MB; JPEG/PNG and PDF only for registration/insurance.
- Use dual-call upload: `POST /driver/documents/upload-url`, S3 PUT, `POST /driver/documents/confirm`; interrupted files cached in IndexedDB.
- Handle `driver.document_rejected`, `driver.kyc_status_changed`, `driver.approved`, `driver.document_reminder`; 3 same-doc rejections map to `ERR_DOCUMENT_REJECTED_LIMIT` escalation.

## Acceptance Criteria
```gherkin
Given a driver has one rejected document
When the driver taps the rejection banner
Then only that document type reopens for capture and successful upload returns it to pending review
```

---
task_id: DRIV-03
component: GPS and Geo-Queue
priority: High
status: Todo
estimated_hours: 18
---
# DRIV-03 - Implement GPS Reporting, Heartbeat, Offline Cache, and H3 Awareness

## Description
Create robust background location reporting with WebSocket first, REST batch fallback, and local development simulator.

## Technical Specifications
- In Desktop Dev Mode use high-accuracy `navigator.geolocation.watchPosition` or the movement simulator; in Tauri Mobile 2.x Production switch automatically to `tauri-plugin-geolocation` with foreground/background location permissions.
- Enable a programmatic wake lock while the driver is online, assigned, or on-trip so mobile OS screen lock does not suspend live location reporting.
- Send `driver.location` every 3s, degraded last-known payload every 10s after 15s GPS loss.
- Send `driver.heartbeat` every 60s; server staleness threshold is 120s; heartbeat can preserve matchability when GPS is stale.
- Offline cache stores FIFO max 30 positions in IndexedDB; on WebSocket reconnect send latest position then `POST /driver/location/batch`.
- Display H3 cell transition events from backend; matching queues are resolution 8 and `last_assigned_at` is server-authoritative.

## Acceptance Criteria
```gherkin
Given WebSocket disconnects while the driver is online
When GPS positions continue locally
Then up to 30 positions are cached and flushed after reconnect
```

---
task_id: DRIV-04
component: Go Online Guards
priority: High
status: Todo
estimated_hours: 12
---
# DRIV-04 - Implement Go Online, Subscription Banners, and Guard Error Recovery

## Description
Build online/offline controls, subscription expiry banners, and guard-specific recovery actions.

## Technical Specifications
- Button states: offline, going_online, online_idle, on_trip, on_break_*; POST `/driver/status`.
- Map guard errors to actions: `ERR_SUBSCRIPTION_EXPIRED` opens subscription screen, `ERR_SUBSCRIPTION_LOCKED_PENDING_APPROVAL` opens pending approval state, `ERR_DRIVER_NOT_APPROVED` opens KYC review state, `ERR_DRIVER_DOCS_PENDING` opens KYC, `ERR_DRIVER_DOCS_EXPIRED` opens reupload, `ERR_BREAK_LIMIT_REACHED` dismisses, `ERR_CASH_HANDSHAKE_PENDING` opens pending payment.
- Subscription banner timeline: hidden 30-8d, yellow 7-4d, amber 3-1d with once-per-day chime, red expiry day with 30m repeating chime, dark red expired non-dismissable.
- Expiry during `on_trip` allows completion; next go-online blocks.

## Acceptance Criteria
```gherkin
Given a driver has an expired subscription
When they tap Go Online
Then the app shows the subscription-specific blocking modal and routes to subscription purchase
```

---
task_id: DRIV-05
component: Subscription
priority: High
status: Todo
estimated_hours: 16
---
# DRIV-05 - Implement Subscription Purchase, Auto-Renew, and Cancellation UI

## Description
Create the driver subscription screen, MyPay hosted checkout flow, auto-renew toggle, and cancellation handling.

## Technical Specifications
- Access points: expiry banner, settings/menu, Go Online guard modal, earnings subscription row.
- Fetch active/history subscriptions; purchase via `POST /driver/subscriptions/purchase` only after admin final approval; create a MyPay payment link from the backend and resume from the saved token.
- Redirect the driver to the hosted MyPay checkout URL; no Stripe or PayPal SDKs and no raw card data ever enter app memory.
- On `driver.subscription_activated`, show success modal, update end date, re-enable Go Online; failed or cancelled checkout stays `pending_payment` with retry messaging.

## Acceptance Criteria
```gherkin
Given a subscription purchase succeeds at the PSP
When the backend webhook activates the plan
Then the app receives `driver.subscription_activated` and immediately refreshes online eligibility
```

---
task_id: DRIV-06
component: Dispatch
priority: High
status: Todo
estimated_hours: 14
---
# DRIV-06 - Implement Dispatch Request Modal and Rejection Penalty Feedback

## Description
Build the ride request modal with 30-second countdown, audio alert, accept/decline actions, and rejection warnings.

## Technical Specifications
- On `dispatch.ride_request`, show pickup, destination/route context, distance, ETA, vehicle type, customer gender badge, and circular SVG countdown from 30s. Hide fare, price, expected direct earnings, booking fee, and promotional discount until the accept transaction succeeds.
- Audio `assets/sounds/dispatch_alert.mp3` plays once at 80% volume; fallback to Tauri notification; muted during breaks defensively.
- Accept sends `dispatch.accept`; decline sends `dispatch.decline`; timeout auto-declines; overlapping requests show server conflict toast.
- UI penalty states: 2 missed warning text, 3rd rejection moved-to-back banner 5s, 3 penalties within rolling 1h shows 15m paused/offline toast.

## Acceptance Criteria
```gherkin
Given a ride request arrives
When the 30-second countdown reaches zero
Then the modal closes, a decline is recorded, and rejection feedback follows the server event
```

---
task_id: DRIV-07
component: Active Trip
priority: High
status: Todo
estimated_hours: 18
---
# DRIV-07 - Implement Four-Screen Active Trip HUD

## Description
Build the driver trip execution UI from assignment through pickup, waiting, navigation, completion, and recovery.

## Technical Specifications
- Screens: heading to pickup, waiting for customer, trip in progress, payment processing/trip complete, and an emergency action surface.
- Map uses route polyline from OSRM `route_encoded`; fallback to red dashed Haversine line on decode failure.
- Geofence visuals: pickup 100m red translucent, dropoff 200m green; start trip has 2s anti-fraud hold.
- When a trip is assigned and active HUD screens open, show the verified customer phone number, a Call button that invokes the mobile system dialer, and a panic button that emits the emergency flow; no in-app VoIP/WebRTC call surface is permitted.
- Rider shared verification info is visible only when the rider gives explicit per-trip consent. The driver may see rider full name, verified phone, profile photo if present, and identity verification status; the driver must never see national ID number, ID document images, KYC documents, or raw banking credentials for the rider.
- On force-close during `in_progress`, relaunch calls `GET /driver/trips/active` and restores the correct HUD screen.

## Acceptance Criteria
```gherkin
Given the app is closed during an in-progress trip
When the driver relaunches
Then the active trip endpoint restores screen 3 with route, customer, fare, and trip state
```

---
task_id: DRIV-08
component: Breaks
priority: Medium
status: Todo
estimated_hours: 12
---
# DRIV-08 - Implement Prayer, Rest, and Fuel Break Modes

## Description
Build the break panel, countdown UI, limits, timeout recovery, and queue-freeze messaging.

## Technical Specifications
- Break types: prayer 20m unlimited, rest 15m 3/day, fuel_stop 15m 2/day; settings-driven durations and limits.
- Break FAB hidden during `on_trip`; break state disables online toggle and dispatch handling.
- Events: `driver.break_started`, `driver.break_timeout`, `driver.returned_from_break`.
- Local fallback timer fires if server timeout event is delayed >2s; timeout modal auto-dismisses after 5s and returns to online map.

## Acceptance Criteria
```gherkin
Given a driver exceeds a rest break duration
When `driver.break_timeout` arrives
Then the app shows moved-to-back feedback and exits break state
```

---
task_id: DRIV-09
component: Cash Handshake
priority: High
status: Todo
estimated_hours: 14
---
# DRIV-09 - Implement Payment Receipt Confirmation and Dispute Screens

## Description
Build driver-facing cash and local-transfer payment completion states and dispute filing UX.

## Technical Specifications
- Payment states: pending_customer, awaiting_driver, confirmed, dispute.
- On `payment.awaiting_driver_confirmation`, show amount, customer name, and the local prompt equivalent to "هل استلمت القيمة؟" with yes/no actions. A no answer freezes the transaction and opens a dispute.
- Confirmation/denial calls `POST /driver/trips/:id/payment/driver-answer`; explicit dispute details can still call `POST /driver/trips/:id/dispute-payment` with reason and description.
- Driver does not act for card or wallet payments; there is no wallet, escrow, commission deduction, or automatic non-cash platform settlement for trip fares. Cash, bank/local transfer, and OnePay/direct transfer are settled directly between rider and driver, and the app only records the driver's receipt confirmation or denial.

## Acceptance Criteria
```gherkin
Given a customer marks a cash trip paid
When the driver disputes with a valid reason
Then the app shows ticket reference `DP-{id}` and moves earnings to held state
```

---
task_id: DRIV-10
component: Direct Earnings Reporting
priority: Medium
status: Todo
estimated_hours: 12
---
# DRIV-10 - Implement Direct Earnings Dashboard

## Description
Create the driver earnings view with zero-commission formulas, subscription status, direct-settlement totals, and no withdrawal flow for trip fares.

## Technical Specifications
- Display `direct_driver_earnings = trip.fare_amount`; no commission deduction; show booking/platform fees separately only when relevant.
- Totals: today direct earnings, trips, online hours, average/hour, selected direct payment methods, subscription active line, and admin-granted subscription-day credits.
- Do not provide withdrawal requests, payable balance, provider transfer status, or payout actions because the platform does not hold trip fares.
- Midnight local refresh rolls daily totals and keeps previous day accessible in week tab.

## Acceptance Criteria
```gherkin
Given a driver has completed trips today
When the earnings dashboard opens
Then displayed direct-earning totals equal 100% of completed fares as confirmed between rider and driver
```

---
task_id: DRIV-11
component: Dispute Tracking
priority: Medium
status: Todo
estimated_hours: 10
---
# DRIV-11 - Implement Driver Dispute Tracking View

## Description
Add a dispute list/detail surface for filed cash payment disputes and real-time status changes.

## Technical Specifications
- Show dispute id, trip id, amount, status, reason, created/resolved timestamps, admin notes where allowed.
- Subscribe to `dispute.status_changed`; update list in real time and show toast when status changes.
- Terminal statuses: resolved_driver_favor, resolved_customer_favor, dismissed.
- Driver earnings display updates after driver-favor or dismissed outcomes.

## Acceptance Criteria
```gherkin
Given a driver has an open dispute
When an admin resolves it in driver favor
Then the dispute view updates status and the earnings summary reflects released funds
```

---
task_id: DRIV-12
component: Driver App Tests
priority: Medium
status: Todo
estimated_hours: 14
---
# DRIV-12 - Add Driver App State, Offline, and UI Safety Tests

## Description
Cover reducer logic, WebSocket event handling, offline recovery, payment flows, and driver-safe UI constraints.

## Technical Specifications
- Test reducers for driver status, trip HUD, subscription, break, cash handshake, and dispute states.
- Simulate WebSocket disconnect during online idle and dispatch window; verify cache, timeout, and rejection behavior.
- Test KYC interrupted upload, admin approval gating before MyPay checkout, active trip restore, driver payment yes/no answers, dispute event, panic activation, and guard error routing.
- Test Desktop Dev Mode GPS provider selection, Tauri Mobile production geolocation/wake-lock activation, and system dialer handoff with verified customer phone after assignment.
- Enforce no `any`, TypeScript strict, minimum touch target checks for primary driver controls where testable.

## Acceptance Criteria
```gherkin
Given automated driver app tests run
When network and WebSocket failure scenarios are simulated
Then the app preserves state, avoids duplicate actions, and recovers from authoritative backend state
```

---
task_id: DRIV-13
component: Support and Emergency
priority: Medium
status: Todo
estimated_hours: 10
---
# DRIV-13 - Implement Driver Support Ticket Screens and Emergency History

## Description
Add the driver-facing support center and emergency history surfaces so incidents and follow-up threads stay accessible after activation.

## Technical Specifications
- Provide a support ticket list, ticket detail view, and reply composer for authenticated drivers.
- Surface panic incident history with timestamps, current status, and links back to the trip that created the incident.
- Keep support and emergency entry points visible from active-trip, earnings, and dispute areas without exposing admin-only notes.
- Ensure the support center reuses the same local state recovery patterns as the rest of the driver app.

## Acceptance Criteria
```gherkin
Given a driver has an open support ticket or panic incident
When they open the support center
Then they can review the thread, see the incident history, and send follow-up messages without leaving the app
```

---
task_id: DRIV-14
component: Driver Route and Screen Blueprint
priority: High
status: Todo
estimated_hours: 8
---
# DRIV-14 - Finalize Driver App Route Map and Operational Screen Contracts

## Description
Complete the driver app planning layer so operational safety, dispatch behavior, subscriptions, KYC, GPS, earnings, support, and emergency flows are implementable without hidden assumptions.

## Technical Specifications
- Define routes/screens for login, KYC onboarding, rejected-document reupload, pending review, subscription purchase/history, go-online guard modal, online map, break panel, dispatch request modal, heading to pickup, waiting for customer, trip in progress, payment confirmation, dispute filing, direct earnings, dispute tracking, support center, panic incident history, settings, and offline/reconnect overlays.
- Each screen must define required DTOs, API calls, WebSocket subscriptions, reducer state, local persistence, loading/empty/error states, retry behavior, and action lockouts.
- Define mobile-specific planning for geolocation permission, background/foreground behavior, wake lock, system dialer handoff, notification fallback, and offline GPS batch cache.
- UI planning must explicitly exclude wallet, card capture, VoIP, WebRTC, and admin-only dispute/support metadata surfaces.

## Acceptance Criteria
```gherkin
Given a driver app screen is selected for implementation
When the screen blueprint is reviewed
Then its contracts, reducer state, subscriptions, safety constraints, persistence rules, and forbidden surfaces are already defined
```

---
task_id: DRIV-15
component: Driver Operational Flow Acceptance Map
priority: Medium
status: Todo
estimated_hours: 6
---
# DRIV-15 - Define End-to-End Driver Journey Flows

## Description
Create implementation-ready driver journey maps that connect onboarding, online eligibility, dispatch, trip execution, payment, earnings, and recovery.

## Technical Specifications
- Map flows for driver registration, KYC upload/reupload, final approval, subscription purchase through MyPay, go-online guard failure and success, GPS loss, dispatch accept/decline/timeout, active trip restore, arrival/start/complete, direct payment confirmation/dispute, earnings review, support follow-up, panic activation, and forced offline by admin.
- Each flow must identify success path, recoverable failure path, terminal path, backend authority point, and WebSocket event sequence.
- Define exact safety-critical UI states for dispatch countdown, on-trip HUD, payment timeout, panic incident lock, and GPS recovery.

## Acceptance Criteria
```gherkin
Given a driver journey is implemented
When QA follows the flow map
Then every command, timeout, state transition, event, and recovery path matches the shared contracts
```

## Driver App Planning Blueprint

The driver app is the operational surface of the platform, so its planning prioritizes safety, fast comprehension, backend authority, and recovery after mobile interruptions. Local state may preserve GPS cache, active HUD state, and pending uploads, but eligibility, queue order, payment, subscription, and dispute state always come from the backend contracts.

### Driver Route and Screen Map

| Route/screen | Reducer state | APIs | WebSocket events | Safety and recovery rules |
| --- | --- | --- | --- | --- |
| `/auth` | `unauthenticated`, `submitting`, `auth_error` | `auth.registerDriver`, `auth.login` | none | successful auth restores KYC, approval, subscription, active trip |
| `/kyc/profile` | `profile_pending` | `driver.updateProfile` | `driver.kyc_status_changed` | full name, age, gender, primary/backup phone and network labels persist locally until accepted |
| `/kyc/documents` | `capturing_document`, `uploading_document`, `upload_error` | upload-url, S3 PUT, confirm upload | `driver.document_rejected`, `driver.document_reminder` | interrupted uploads resume from IndexedDB manifest |
| `/kyc/review` | `under_review`, `reupload_required`, `approved` | document status read | `driver.approved`, `driver.kyc_status_changed` | approval refreshes go-online eligibility |
| `/subscription` | `subscription_locked_pending_approval`, `subscription_loading`, `active`, `pending_payment`, `expired` | purchase, active, history, cancel, auto-renew | `driver.subscription_activated`, `driver.subscription_expired`, `driver.subscription_expiring_soon`, `driver.subscription_days_credited` | hosted MyPay only after admin approval; no raw card data |
| `/online` | `offline`, `going_online`, `online_idle`, `gps_degraded`, `reconnecting` | `driver.setStatus`, location APIs | `driver.cell_transition`, `monitor.driver_heartbeat` scoped to driver | go-online guard maps each error to exact action |
| dispatch modal | `dispatch_pending`, `accepting`, `declining`, `timed_out` | WebSocket accept/decline | `dispatch.ride_request`, `dispatch.ride_expired`, `dispatch.trip_assigned`, `driver.queue_demotion` | 30s countdown, fare hidden until accept commit, duplicate offers ignored by offer id |
| `/trip/:tripId/pickup` | `assigned`, `heading_to_pickup` | active trip, arrive | `driver.location`, `trip.eta`, `direct_p2p.rider_info_consent_changed`, `panic.*` | customer shared info visible only after rider consent; ID documents never visible |
| `/trip/:tripId/waiting` | `arrived`, `waiting_customer` | start trip | `trip.status_changed`, `panic.*` | start requires anti-fraud hold and backend acceptance |
| `/trip/:tripId/in-progress` | `in_progress` | complete trip, panic | `trip.status_changed`, `trip.eta`, `panic.*` | wake lock and GPS reporting remain active |
| `/trip/:tripId/payment` | `pending_customer`, `awaiting_driver`, `confirming_received`, `denying_received`, `disputing`, `confirmed` | driver payment answer, dispute payment | `payment.awaiting_driver_confirmation`, `payment.confirmed`, `payment.disputed` | driver answers "هل استلمت القيمة؟"; duplicate commands locked; no auto-confirm path |
| `/earnings` | `earnings_loading`, `earnings_ready` | earnings summary | support/subscription-credit events where relevant | direct earnings equal 100% fare; no withdrawal or payout controls |
| `/disputes` | `dispute_list`, `dispute_detail` | dispute list/detail | `dispute.status_changed` | released funds refresh earnings after terminal state |
| `/support` | `support_list`, `support_detail`, `replying` | support list/create/reply | `support.ticket_created`, `support.ticket_updated` | admin-only notes hidden |
| `/panic` | `panic_history`, `panic_active` | panic history/create | `panic.activated`, `panic.resolved` | active incident pins HUD entry |
| global reconnect overlay | `offline_cache`, `reconnecting`, `server_sync` | active trip, batch location | resubscribe by driver/session | latest backend active trip wins |

### Driver State Machines

The app keeps separate reducers for `driverAvailability`, `tripHud`, `cashHandshake`, `subscription`, `kyc`, `gps`, and `support`. Reducers consume generated FSM fixtures from the shared matrix. Cross-reducer changes are coordinated by backend events, not local assumptions. For example, `payment.confirmed` updates `cashHandshake`, then triggers an informational earnings refresh; it does not create a payable balance locally.

### GPS and Mobile Runtime Contract

Desktop development may use `navigator.geolocation` or the simulator. Production mobile planning requires Tauri 2 capability permissions for geolocation and notification behavior, with a wake lock while the driver is online, assigned, on-trip, or awaiting payment confirmation. GPS sends live 3s WebSocket updates when connected. After GPS loss over 15s the app sends degraded last-known payloads every 10s. After WebSocket loss, the app stores up to 30 FIFO positions in IndexedDB and flushes latest-first state plus batch history on reconnect.

SQLite is never the mobile cache; IndexedDB is used for driver-side resumable state. Backend remains responsible for queue membership, H3 hysteresis, and `last_assigned_at`.

### Driver Operational Journey Map

| Journey | Success path | Recoverable failures | Terminal/blocking failures |
| --- | --- | --- | --- |
| onboarding | register, complete profile, upload 8 docs, await background check, receive approval | interrupted upload, rejected single doc, reminder event | repeated doc rejection limit, failed background check |
| subscription | after admin approval choose plan, receive MyPay link, return to pending state, wait for webhook activation | checkout cancelled, app relaunch with pending token, provider retry, admin day credit received | pending approval blocks checkout; expired subscription blocks go-online after grace |
| go online | pass KYC/subscription/suspension/cash guards, start GPS, enter H3 queue | GPS degraded, WebSocket reconnect, settings refresh | docs expired, active suspension, unresolved cash handshake |
| dispatch | receive offer, review pickup/destination/customer gender with fare hidden, accept or decline within 30s, see fare only after acceptance | timeout, overlapping stale offer, reconnect | rejection penalty forces queue demotion/offline pause |
| trip execution | pickup, arrive, start, navigate, complete | route decode fallback, soft geofence override, active trip restore | backend terminal cancellation |
| payment | wait customer paid claim, verify permitted rider shared info if consent exists, answer whether value was received directly by cash, bank/local transfer, or OnePay/direct transfer, receive terminal payment or dispute event | customer delay, driver answer timeout opens dispute, duplicate command | dispute remains held until admin review; platform never holds funds |
| earnings review | review direct earnings and subscription credits | disputed trips excluded or marked held for evidence | no payout path exists because fares are direct |
| support/panic | activate incident or ticket from HUD, follow updates | reconnect and idempotent retry | active panic already exists; route to incident |

### Driver UI Acceptance Constraints

Primary controls on operational screens use minimum 56x56 touch targets, body text is at least 16px, and dispatch/HUD decisions must be understandable within 1.5 seconds. Safety-critical controls are visually distinct from routine controls. No screen may expose wallet top-up, stored card capture, VoIP/WebRTC calling, admin-only dispute notes, internal support notes, raw location history beyond the current operational need, or provider secrets.
