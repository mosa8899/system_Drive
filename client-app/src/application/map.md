# map.md — client-app/src/application

## Overview

Application composition owns bootstrapping, routing, dependency wiring, and
top-level session lifecycle for the customer desktop app.

## Single Responsibility Registry

| file | responsibility |
| --- | --- |
| `SystemDrive_CustomerApplication_DesktopBootstrap.tsx` | React and query-client entrypoint |
| `SystemDrive_CustomerApplication_Root.tsx` | route composition, session restore, and realtime wiring |

## Rules

Application composition does not implement feature business rules or raw network
calls. It injects shared transports into feature screens.
