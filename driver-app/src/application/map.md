# map.md — driver-app/src/application

## Overview

Application composition owns driver bootstrapping, routing, dependency wiring,
and secure session lifecycle.

## Single Responsibility Registry

| file | responsibility |
| --- | --- |
| `SystemDrive_DriverApplication_DesktopBootstrap.tsx` | React and query-client entrypoint |
| `SystemDrive_DriverApplication_Root.tsx` | route composition, session restore, and realtime wiring |

## Rules

Composition injects feature dependencies and does not duplicate dispatch or
presence policy.
