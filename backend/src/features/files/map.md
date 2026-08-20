# map.md — backend/src/features/files

## Overview
Bounded context for object-storage-backed file metadata. SQLite owns only `file_objects` and `file_access_audit`; raw bytes never enter SQLite and raw `object_key_ciphertext` never leaves the server.

## Module Architecture Pattern
Policy domain owns validation, retention mapping, and audit; controllers expose only `file_ref` and short-lived signed URLs.

## File Registry & Single Responsibilities

| directory | responsibility |
| --- | --- |
| `domain/` | checksum/retention/scan-state rules, ownership and trip-participant guards |
| `controllers/` | intent/complete/signed-access HTTP surface |
| `map.md` | bounded-context ownership |

## Rules
- Never persist raw file bytes in SQLite and never return `bucket` or `object_key_ciphertext`.
- Signed URLs expire within `file_signed_access_ttl_seconds` and every access is append-audited.
