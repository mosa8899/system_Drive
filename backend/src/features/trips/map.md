# map.md — backend/src/features/trips

## Overview

Trip features own customer/driver lifecycle-adjacent transport and policies.

## File Registry

| directory | responsibility |
| --- | --- |
| `controllers/` | trip-bound operational REST adapters |
| `domain/` | trip-bound operational invariants |

## Rules

Trip state transitions remain backend-authoritative and are committed before
events are published.
