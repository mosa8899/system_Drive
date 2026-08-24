# map.md — admin-dashboard/src/features/operations

## Overview

Operations owns small reusable status cards for supported administrative
collections and keeps presentation separate from transport.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `SystemDrive_AdminOperationalCollection_Card.tsx` | loading, error, empty, and row rendering |
| `SystemDrive_AdminOperationalMutation_Hook.ts` | permissioned KYC and dispute mutations |

## Rules

Cards render only DTO fields already exported by `@system-drive/shared`.
