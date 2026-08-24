# map.md — shared/src/api

## Overview

This module centralizes typed communication between the Tauri applications and the
System Drive backend. It hides bearer-token refresh, REST envelopes, reconnect
signals, and idempotent request identifiers from presentation components.

## Module Architecture Pattern

Dependency-injected transport adapters. The module defines small storage and
WebSocket interfaces so its business-neutral code remains testable without a
desktop runtime; each Tauri app supplies secure native implementations.

## Exposed APIs & Hooks

- `SystemDriveAuthenticatedRestTransport`: typed `/api/v1` request execution and
  single-flight refresh rotation.
- `SystemDriveRealtimeConnectionManager`: authenticated connection lifecycle and
  event fan-out over an injected socket adapter.
- `SystemDriveSecureSessionStorage`: asynchronous secure-token storage contract.
- `SystemDriveIdempotencyRequestIdentifier`: generated request identifiers.

## Internal Dependencies

Imports only `shared/contracts` and `shared/errors`. This module does not import
React, application route code, or any concrete Tauri plugin.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `SystemDrive_SecureSessionStorage_Contract.ts` | secure token-storage interface and session snapshot |
| `SystemDrive_AuthenticatedRestTransport_Client.ts` | REST envelopes, bearer refresh, and typed failures |
| `SystemDrive_AuthenticatedRestTransport_FetchBinding_RegressionTest.ts` | regression proof for Window-bound fetch calls |
| `SystemDrive_RealtimeConnection_Manager.ts` | socket lifecycle, subscriptions, and reconnect state |
| `SystemDrive_IdempotencyRequestIdentifier_Generator.ts` | UUID-like client request identity generation |
| `map.md` | module ownership and layering rules |

## Rules

- Only this module sends authenticated HTTP requests.
- A refresh token is never returned to caller code after it reaches secure storage.
- Realtime events are hints; callers refetch durable REST truth after reconnect.
