# map.md — driver-app/src/features/vehicle-change

## Overview
Driver vehicle-change presentation lists owner-only requests and creates new `pending` requests whose admin review seeds the `reset_required` KYC flow.

## Module Architecture Pattern
Thin hook over TanStack Query; components own only form state.

## Exposed APIs & Hooks
- `SystemDrive_useDriverVehicleChange(transport)` — paged list and idempotent create.

## Internal Dependencies
Depends on `@system-drive/shared` and TanStack Query only.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `SystemDrive_DriverVehicleChange_Hook.ts` | REST list/create and query invalidation |
| `SystemDrive_DriverVehicleChange_RequestScreen.tsx` | form and history rendering |
| `map.md` | module ownership |
