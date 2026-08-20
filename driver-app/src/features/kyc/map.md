# map.md — driver-app/src/features/kyc

## Overview
Driver KYC presentation covers profile display, document completeness, signed-intent upload, and review submission without duplicating backend validation.

## Module Architecture Pattern
Hook over TanStack Query and the signed-intent file adapter. Components handle only rendering and file selection.

## Exposed APIs & Hooks
- `SystemDrive_useDriverKyc(transport)` — profile/documents queries, patch, upload via intent, submit.

## Internal Dependencies
Depends on `@system-drive/shared`, `platform/files`, TanStack Query. It never computes approval locally.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `SystemDrive_DriverKyc_ProfileAndDocuments_Hook.ts` | queries, mutations, intent upload |
| `SystemDrive_DriverKyc_ProfileAndDocuments_Screen.tsx` | profile view, 8-type upload, submit guard |
| `map.md` | module ownership |
