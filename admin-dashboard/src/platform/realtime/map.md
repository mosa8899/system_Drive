# map.md — admin-dashboard/src/platform/realtime

## Overview

Realtime adapters connect the admin app to the authenticated Tauri WebSocket
and let the application invalidate REST queries after monitor/settings events.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `SystemDrive_AdminTauriWebSocket_Adapter.ts` | native WebSocket implementation |

## Rules

WebSocket is an invalidation hint only; REST remains the source of truth.
