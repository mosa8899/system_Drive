# map.md — backend/config

## Overview

This directory contains environment-specific Loco server configuration for the
System Drive backend. The YAML files control database connectivity, logging,
HTTP binding, and middleware policy without embedding those concerns in Rust.

## Module Architecture Pattern

Declarative environment configuration consumed by Loco's runtime loader.

## Exposed APIs & Hooks

The directory exposes no application hooks or HTTP handlers; `development.yaml`
and `staging.yaml` are loaded by the backend binary according to the selected
Loco environment.

## Internal Dependencies

The files are consumed by `backend/src/bin/main.rs` and interpreted by
`loco-rs`. Values must remain compatible with `loco_rs::config::Config`.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `development.yaml` | local SQLite, logging, CORS, and development server policy |
| `staging.yaml` | staging SQLite, logging, CORS, and server policy |
| `map.md` | configuration registry and ownership rules |

## Rules

- Keep secrets in environment variables or `backend/.env`; do not commit them.
- Keep CORS origins explicit and limited to known application origins.
- Any new middleware setting must be reflected in both environment files when
  the behavior is required by the shared desktop applications.
