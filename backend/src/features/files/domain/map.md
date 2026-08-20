# map.md — backend/src/features/files/domain

## Overview
Durable policy for `file_objects` metadata, checksum validation, retention classification, and `file_access_audit` signed-URL issuance.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `file_object_intent_policy.rs` | upload-intent creation, completion, signed-access authorization, audit |
| `map.md` | module ownership |
