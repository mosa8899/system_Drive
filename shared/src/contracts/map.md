# map.md — shared/src/contracts

## Overview

This directory defines the TypeScript wire contracts shared by future Tauri applications and the Rust backend. It mirrors the canonical endpoint, event, envelope, and DTO definitions in `docs/contracts.md`.

## Module Architecture Pattern

Small domain-oriented TypeScript contract modules re-exported through `index.ts`. Contracts contain types and interfaces only; they do not perform API calls or embed UI behavior.

## Exposed APIs & Hooks

The module exposes TypeScript interfaces for REST request/response envelopes and WebSocket payloads. It exposes no runtime hooks and must not contain fetch logic.

## Internal Dependencies

Contract files depend only on sibling enum/error modules and TypeScript type imports. Frontend API clients will consume these contracts from `shared/src/index.ts`.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `index.ts` | shared REST envelopes, identity, driver, admin, payment, and support contracts |
| `trips.ts` | trip, dispatch, location, lifecycle, and payment event payload contracts |
| `operational_support_file_notification_contracts.ts` | support, panic, rating, file-upload, device, and driver-operation DTOs |
| `map.md` | registry and contract synchronization rules |

## Rules

- Every new public field must be added to `docs/contracts.md` first.
- Keep names identical to the canonical DTO names and use type-only imports.
- Do not add raw API fetching logic to contract files.
