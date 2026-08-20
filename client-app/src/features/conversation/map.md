# map.md — client-app/src/features/conversation

## Overview
Customer trip-conversation presentation owns lazy conversation creation after `driver_assigned` and reliable message delivery during short disconnections.

## Module Architecture Pattern
Custom hook over TanStack Query and a Zustand outbox. Components never call `fetch` directly; all transports go through the injected authenticated client.

## Exposed APIs & Hooks
- `SystemDrive_useCustomerTripConversation(transport, tripId, isRealtimeConnected)` — reads conversation, sends idempotent messages, flushes outbox on reconnect.

## Internal Dependencies
Depends on `@system-drive/shared`, TanStack Query, Zustand, and `platform/files` for optional proof attachments. It does not import backend modules.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `SystemDrive_CustomerTripConversation_OutboxStore.ts` | in-memory pending queue with FIFO retry |
| `SystemDrive_CustomerTripConversation_Hook.ts` | query, mutation, outbox flush, and realtime invalidation |
| `SystemDrive_CustomerTripConversation_Screen.tsx` | ordered message list and frozen-state rendering |
| `map.md` | module ownership |
