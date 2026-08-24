# map.md — admin-dashboard/src

## Overview

This source tree composes the operational admin desktop application around the
shared contracts and authenticated transport. It contains no backend policy or
raw storage access.

## Module Architecture Pattern

Application composition depends on feature hooks and platform adapters; feature
components render server state but do not perform direct network calls.

## File Registry & Single Responsibilities

| directory | responsibility |
| --- | --- |
| `application/` | top-level query client, router, and session lifecycle |
| `features/` | admin screens and custom hooks |
| `platform/` | Tauri security, realtime, and UI adapters |
| `SystemDrive_ViteEnvironment_Definitions.d.ts` | Vite environment typing |

## Rules

Use `HashRouter`, TanStack Query for REST state, Zustand only for transient UI
state, and the shared `SystemDriveAuthenticatedRestTransport` for requests.
