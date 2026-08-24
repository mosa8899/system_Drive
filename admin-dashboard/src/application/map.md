# map.md — admin-dashboard/src/application

## Overview

Application composition owns the dashboard query client, secure-session restore,
authenticated realtime lifecycle, and Tauri-compatible route table.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `SystemDrive_AdminApplication_DesktopBootstrap.tsx` | React and QueryClient entrypoint |
| `SystemDrive_AdminApplication_Root.tsx` | session restore, routing, and realtime invalidation |

## Rules

This layer wires dependencies only. It does not implement admin mutation rules
or embed raw transport calls.
