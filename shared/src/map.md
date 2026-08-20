# map.md — shared/src

## Overview

This module provides reusable TypeScript contracts and frontend runtime services for
the System Drive desktop applications. It contains no application screens and keeps
all wire shapes aligned with `docs/contracts.md`.

## Module Architecture Pattern

Domain-oriented shared package. `contracts` defines wire types only; `api` owns
typed REST, WebSocket, secure-session, and reconnect primitives; `ui` owns neutral
RTL-aware presentation primitives and design tokens.

## Exposed APIs & Hooks

- `contracts/`: canonical DTOs and envelopes; no network effects.
- `api/`: authenticated REST client, token refresh, Tauri WebSocket client, and
  idempotent mutation helpers used by both desktop applications.
- `ui/`: accessible visual primitives and CSS tokens; no product domain rules.

## Internal Dependencies

Shared runtime code may import Tauri guest APIs and sibling contracts. It must not
import either desktop application. Applications import this package through its
public barrel exports only.

## File Registry & Single Responsibilities

| file or directory | responsibility |
| --- | --- |
| `index.ts` | public package exports |
| `contracts/` | canonical wire contracts |
| `enums/` | canonical enum unions |
| `errors/` | canonical API error types |
| `permissions/` | administrative permission bitmasks |
| `fixtures/` | deterministic contract fixtures |
| `api/` | typed transport, session, WebSocket, and reconnect services |
| `ui/` | shared accessible UI primitives and visual tokens |
| `map.md` | package architecture and ownership rules |

## Rules

- Public wire changes begin in `docs/contracts.md`, then mirror into `contracts/`.
- API calls live only in `api/`; components and contract files never fetch directly.
- Access and refresh tokens are stored through Stronghold, never browser storage.
