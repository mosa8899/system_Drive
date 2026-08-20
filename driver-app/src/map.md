# map.md — driver-app/src

## Overview

This source module contains the driver React composition layer. It renders KYC,
presence, dispatch, lifecycle, and settlement state from canonical backend responses
without duplicating matching or subscription policy locally.

## Module Architecture Pattern

Route components compose feature hooks and shared transport services. TanStack Query
owns durable server reads while lightweight local state owns current dispatch offer
and short-lived GPS/realtime status.

## Exposed APIs & Hooks

- Driver root restores the secure session and reconnects realtime delivery.
- Presence/dispatch and active-trip screens consume the shared typed REST transport.

## Internal Dependencies

Imports `@system-drive/shared`, React, TanStack Query, React Router, and Tauri
guest plugins. It never imports the customer application or backend Rust modules.

## File Registry & Single Responsibilities

| directory | responsibility |
| --- | --- |
| `application/` | React bootstrap, route composition, and dependency wiring |
| `features/authentication/` | driver login feature |
| `features/presence-dispatch/` | driver presence and offer-decision feature |
| `features/active-trip/` | lifecycle and payment confirmation with embedded conversation |
| `features/conversation/` | trip conversation with outbox for short disconnections |
| `features/kyc/` | profile, document completeness, signed-intent upload, and KYC submit |
| `features/vehicle-change/` | owner-only vehicle-change requests and pending/approved lifecycle |
| `features/location/` | 3s live snapshots, H3 debounce, buffer, and batch recovery |
| `features/safety-support/` | panic and support feature |
| `platform/security/` | Stronghold session and runtime configuration |
| `platform/realtime/` | native authenticated WebSocket adapter |
| `platform/files/` | signed-intent upload, sha256, complete, signed-access helpers |
| `platform/ui/` | RTL design tokens and accessible base styling |

## Rules

- Only the server determines driver eligibility, queue order, and offer validity.
- Offline GPS samples are never treated as live state; they are replayed only through
  the batch endpoint after a reconnect.
- MyPay paid checkout stays unavailable while its provider contract is blocked.
