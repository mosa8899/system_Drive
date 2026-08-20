# map.md — client-app/src/features/booking

## Overview

Booking owns customer estimate and trip-creation presentation while all pricing,
eligibility, and idempotency decisions remain server-authoritative.

## Single Responsibility Registry

| file | responsibility |
| --- | --- |
| `SystemDrive_CustomerBooking_Screen.tsx` | estimate and trip creation form |

## Rules

No local fare calculation or raw fetch logic is permitted.
