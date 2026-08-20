# map.md — driver-app/src/features/active-trip

## Overview

Active-trip owns driver lifecycle transitions and direct-settlement confirmation.

## Single Responsibility Registry

| file | responsibility |
| --- | --- |
| `SystemDrive_DriverActiveTrip_LifecycleAndPayment_Screen.tsx` | lifecycle, payment confirmation, and embedded conversation |

## Rules

Every transition uses a server-generated state response and an idempotency key.
