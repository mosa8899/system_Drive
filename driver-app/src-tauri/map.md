# map.md — driver-app/src-tauri

## Overview

This native module packages the driver React application. It registers only secure
session, local-outbox, and authenticated realtime plugins for the main window.

## Module Architecture Pattern

Thin Tauri shell with no local business policy. Driver eligibility, location
acceptance, trip transitions, and subscription state remain backend-authoritative.

## File Registry & Single Responsibilities

| file or directory | responsibility |
| --- | --- |
| `src/lib.rs` | plugin initialization and application run function |
| `src/main.rs` | binary entrypoint |
| `capabilities/driver_main_window_capability.json` | least-privilege window grants |
| `tauri.conf.json` | shell, CSP, bundle, and Vite configuration |
| `Cargo.toml` | native crate dependencies |
| `build.rs` | Tauri build integration |
| `map.md` | native-shell ownership rules |

## Rules

- CSP is always enabled and only permits registered API/WebSocket origins.
- Plugin grants are scoped to the main window.
- No native command replaces the backend presence or dispatch FSM.
