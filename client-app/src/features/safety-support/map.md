# map.md — client-app/src/features/safety-support

## Overview

Safety and support owns customer panic activation, rating, and support-ticket
entry points.

## Single Responsibility Registry

| file | responsibility |
| --- | --- |
| `SystemDrive_CustomerSafetyRatingAndSupport_Screen.tsx` | panic, rating, and support workflows |

## Rules

Emergency and support mutations are sent through the typed authenticated
transport and must remain participant-bound on the backend.
