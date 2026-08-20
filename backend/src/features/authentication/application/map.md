# map.md — backend/src/features/authentication/application

## Overview

Application services coordinate authenticated request context, JWT/session
security, rate limits, and audit recording for authentication use cases.

## File Registry

| file | responsibility |
| --- | --- |
| `authentication_security_and_password_recovery.rs` | authenticated identity, authorization, rate limits, and password recovery support |

## Rules

This layer may depend on infrastructure entities and typed errors, but it does
not define Axum routes. HTTP handlers remain in `controllers/auth`.
