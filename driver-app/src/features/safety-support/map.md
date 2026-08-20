# map.md — driver-app/src/features/safety-support

## Overview

Driver safety and support contains panic activation and owner-only support-ticket
entry points.

## Single Responsibility Registry

| file | responsibility |
| --- | --- |
| `SystemDrive_DriverSafetyAndSupport_Screen.tsx` | driver panic and support workflows |

## Rules

The backend remains the authority for trip membership and incident state.
