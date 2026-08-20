# map.md — client-app/src-tauri

## Overview

This native module packages the customer React application and registers only the
Tauri plugins required for secure session storage, application-local outbox data,
and authenticated realtime communication.

## Module Architecture Pattern

Thin Tauri shell. There are no business commands: policy remains in the Rust Loco
backend and the native shell merely exposes plugin capabilities to the main window.

## File Registry & Single Responsibilities

| file or directory | responsibility |
| --- | --- |
| `src/lib.rs` | plugin initialization and native application run function |
| `src/main.rs` | binary entrypoint |
| `capabilities/customer_main_window_capability.json` | least-privilege main-window grants |
| `tauri.conf.json` | bundle, Vite, CSP, and window configuration |
| `Cargo.toml` | native dependencies |
| `build.rs` | Tauri build integration |
| `map.md` | native-shell ownership rules |

## Rules

- CSP must remain enabled and restrict `connect-src` to approved API/WS origins.
- Plugin permissions are granted only to the `main` window.
- The native shell must not replicate API business rules.
