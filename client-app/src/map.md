# map.md — client-app/src

## Overview

This source module contains the customer-facing React composition layer. It turns
canonical contracts into accessible Arabic-first screens while leaving transport,
security, and server policy to shared runtime modules and the backend.

## Module Architecture Pattern

Route components compose feature hooks and shared UI primitives. Each feature owns
only its screen behavior; authenticated API calls and realtime connection setup are
in dedicated runtime adapters.

## Exposed APIs & Hooks

- Customer root bootstraps secure session restoration and realtime lifecycle.
- Authentication/booking and active-trip/payment components call the injected
  shared authenticated REST transport.

## Internal Dependencies

Imports `@system-drive/shared`, React, TanStack Query, React Router, Zustand, and
Tauri guest plugins. It has no direct backend imports.

## File Registry & Single Responsibilities

| directory | responsibility |
| --- | --- |
| `application/` | React bootstrap, route composition, and dependency wiring |
| `features/authentication/` | customer authentication feature |
| `features/booking/` | estimate and trip creation feature |
| `features/active-trip/` | active trip, direct-P2P proof via signed intent, and embedded conversation |
| `features/conversation/` | lazy trip conversation with outbox for short disconnections |
| `features/safety-support/` | panic, rating, and support feature |
| `platform/security/` | Stronghold session and runtime configuration |
| `platform/realtime/` | native authenticated WebSocket adapter |
| `platform/files/` | sha256, upload-intent, PUT, complete, and signed-access helpers |
| `platform/ui/` | RTL design tokens and accessible base styling |

## Rules

- Access tokens never enter browser storage or URL state.
- Booking and payment mutations create idempotency identifiers before dispatch.
- Events trigger query invalidation; they never replace durable REST reads.
