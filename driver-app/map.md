# map.md — driver-app

## Overview

This Tauri desktop application is the driver-facing System Drive client. It covers
driver authentication, KYC, presence, dispatch, location recovery, trip lifecycle,
conversation, direct settlement, support, panic, and vehicle-change workflows.

## Module Architecture Pattern

Feature-oriented React application over `@system-drive/shared`. TanStack Query
owns REST state while Zustand owns presence, GPS buffering, WebSocket connectivity,
and short-lived outbox state; HashRouter provides desktop-safe navigation.

## Exposed APIs & Hooks

The application exposes no public APIs. Feature hooks consume the shared typed API
and realtime clients, which call only canonical `/api/v1` routes and events.

## Internal Dependencies

Depends on `@system-drive/shared`, Tauri Stronghold/WebSocket/Store plugins, React,
TanStack Query, Zustand, and React Router. It must not import `client-app`.

## File Registry & Single Responsibilities

| file or directory | responsibility |
| --- | --- |
| `src/` | driver routes, feature hooks, and application composition |
| `src-tauri/` | native shell, plugin registration, CSP, and least-privilege capabilities |
| `map.md` | application architecture and ownership rules |

## Rules

- GPS samples are buffered locally only during short disconnections, then sent by
  `driver.publishBatchLocation` in chronological order.
- A dispatch offer is actionable only while its server `expires_at` remains future.
- Paid MyPay checkout remains unavailable until the provider contract is frozen.
