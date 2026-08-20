# map.md — client-app

## Overview

This Tauri desktop application is the customer-facing System Drive client. It
orchestrates booking, active-trip recovery, conversation, direct settlement,
support, and panic workflows without owning backend policy.

## Module Architecture Pattern

Feature-oriented React application over `@system-drive/shared`. TanStack Query
owns REST server state while Zustand owns transient connectivity, outbox, and
screen-local state; HashRouter owns Tauri-compatible navigation.

## Exposed APIs & Hooks

The application exposes no cross-application APIs. Its route hooks invoke only the
shared typed API and realtime clients, which call the canonical `/api/v1` endpoints.

## Internal Dependencies

Depends on `@system-drive/shared`, Tauri Stronghold/WebSocket/Store plugins, React,
TanStack Query, Zustand, and React Router. It must not import `driver-app`.

## File Registry & Single Responsibilities

| file or directory | responsibility |
| --- | --- |
| `src/` | customer routes, feature hooks, and application composition |
| `src-tauri/` | native shell, plugin registration, CSP, and least-privilege capabilities |
| `map.md` | application architecture and ownership rules |

## Rules

- No raw fetch or WebSocket construction inside React components.
- Booking and settlement mutations generate and retain idempotency keys.
- Reconnect refetches active-trip and conversation truth before rendering live state.
