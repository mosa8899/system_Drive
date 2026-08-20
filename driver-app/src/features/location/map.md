# map.md — driver-app/src/features/location

## Overview
Driver live-location presentation handles per-tick durable snapshots, H3 debounce, and reconnect batch compensation without duplicating matching policy.

## Module Architecture Pattern
Zustand buffer plus interval-driven geolocation hook. Components never compute H3 or queue keys locally.

## Exposed APIs & Hooks
- `SystemDrive_useDriverLocationBatchingAndRecovery(options)` — single publish, batch flush, watch lifecycle.

## Internal Dependencies
Depends on `@system-drive/shared`, Zustand, and browser Geolocation API. Uses only the prescribed REST endpoints.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `SystemDrive_DriverLocation_BufferStore.ts` | 200-sample in-memory FIFO buffer |
| `SystemDrive_DriverLocation_BatchingAndRecovery_Hook.ts` | watchPosition, 3s tick, single/batch publish |
| `SystemDrive_DriverLocation_StatusIndicator.tsx` | buffer count and manual flush controls |
| `map.md` | module ownership |
