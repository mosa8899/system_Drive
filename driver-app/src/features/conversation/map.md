# map.md — driver-app/src/features/conversation

## Overview
Driver trip-conversation presentation ensures only assigned-trip participants exchange messages with server-side sequence ordering.

## Module Architecture Pattern
Zustand outbox plus TanStack Query hook; components delegate all network work to the hook.

## Exposed APIs & Hooks
- `SystemDrive_useDriverTripConversation(transport, tripId, isRealtimeConnected)` — read, send, flush, and realtime invalidation.

## Internal Dependencies
Depends on `@system-drive/shared`, TanStack Query, Zustand. Notifies global realtime manager for refetch.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `SystemDrive_DriverTripConversation_OutboxStore.ts` | pending FIFO queue |
| `SystemDrive_DriverTripConversation_Hook.ts` | query/mutation/outbox orchestration |
| `SystemDrive_DriverTripConversation_Screen.tsx` | ordered list and frozen-state UI |
| `map.md` | module ownership |
