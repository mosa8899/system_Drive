# map.md — admin-dashboard

## Overview

This Tauri desktop application is the operational administration console for
System Drive. It reads the canonical `/api/v1` admin surface, keeps sensitive
actions behind server-side permission checks, and never becomes a second source
of business rules.

## Module Architecture Pattern

Feature-First Clean Architecture: `application/` composes routes and session
lifecycle, `features/` owns screens and custom hooks, and `platform/` owns
Stronghold, realtime, runtime configuration, and visual tokens.

## Exposed APIs & Hooks

The dashboard exposes no public API. Feature hooks call only the shared
authenticated REST transport and invalidate TanStack Query data after a server
mutation or monitor event.

## Internal Dependencies

The app depends on `@system-drive/shared`, React, React Router, TanStack Query,
Zustand, Tauri Stronghold, and Tauri WebSocket. It must not import `client-app`
or `driver-app`, and React components must not contain raw fetch logic.

## File Registry & Single Responsibilities

| file or directory | responsibility |
| --- | --- |
| `src/application/` | bootstrapping, routing, and session composition |
| `src/features/authentication/` | administrative login screen |
| `src/features/overview/` | read-only operational dashboard and query hook |
| `src/features/operations/` | supported admin list queries and status cards |
| `src/platform/security/` | runtime configuration and Stronghold storage |
| `src/platform/realtime/` | authenticated Tauri WebSocket adapter |
| `src/platform/ui/` | RTL visual tokens and dashboard layout styles |
| `vite.config.ts` | Vite development server, environment prefix, and Tauri build-tree watcher exclusions |
| `src-tauri/` | native shell, CSP, and least-privilege capabilities |
| `map.md` | ownership and architecture rules for this app |

## Rules

- The backend `permissions_mask` is authoritative; UI visibility is only a usability hint.
- Secrets are never placed in browser storage or displayed unmasked.
- The dashboard reads only DTOs already defined in `shared/src/contracts`.
- New endpoints, states, events, or DTO fields require a contract update first.
