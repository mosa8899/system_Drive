# map.md — client-app/src/features/active-trip

## Overview

Active-trip screens restore durable customer trip state and expose cancellation
and direct-settlement actions.

## Single Responsibility Registry

| file | responsibility |
| --- | --- |
| `SystemDrive_CustomerActiveTrip_AndPayment_Screen.tsx` | active trip, cancellation, proof via signed intent (onepay/local_transfer), and embedded conversation |

## Rules

Realtime events invalidate queries; they do not replace REST truth.
