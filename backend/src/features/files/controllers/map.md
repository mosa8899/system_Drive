# map.md — backend/src/features/files/controllers

## Overview
HTTP adapters for file-object lifecycle: upload intent creation, pending-to-clean promotion, and short-lived signed access.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `file_object_upload_operations.rs` | `POST /api/v1/files/uploads`, `/complete`, `/signed-access` — envelope, auth, and audit delegation |
| `map.md` | module ownership |
