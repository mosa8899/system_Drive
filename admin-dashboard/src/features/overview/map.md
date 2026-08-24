# map.md — admin-dashboard/src/features/overview

## Overview

Overview presents the first operational Phase 15 slice from already-defined
admin list endpoints: KYC review, disputes, direct payments, plans, settings,
and break policies.

## Exposed APIs & Hooks

`useSystemDriveAdminOperationalOverview` accepts an authenticated shared REST
transport and returns TanStack Query states for the supported read endpoints.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `SystemDrive_AdminOperationalOverview_Hook.ts` | canonical REST query composition |
| `SystemDrive_AdminOperationalOverview_Screen.tsx` | responsive RTL dashboard presentation |

## Rules

No analytics/export fields are inferred because their DTOs are not yet fixed in
`docs/contracts.md`.
