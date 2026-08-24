# map.md — admin-dashboard/src-tauri

## Overview

The native shell owns the administrative window, CSP, and Stronghold/WebSocket
plugin registration. It does not implement backend authorization or business
rules.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `Cargo.toml` | native dependencies |
| `build.rs` | Tauri build metadata |
| `src/lib.rs` | plugin registration and command handler |
| `src/main.rs` | desktop entrypoint |
| `tauri.conf.json` | window, build, and CSP policy |
| `capabilities/admin_main_window_capability.json` | least-privilege permissions |
| `SystemDrive_AdminOperationalConsole_ApplicationIcon.svg` | source vector for generated desktop application icons |
| `icons/` | Tauri-generated platform icon assets |

## Rules

Keep CSP explicit and include only API/WebSocket origins required by the
dashboard. Do not add broad filesystem permissions.
