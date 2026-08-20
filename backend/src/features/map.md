# map.md — backend/src/features

## Overview

This directory is the bounded-context boundary for the backend. Each feature
contains transport adapters and domain policies for one business capability.

## Module Architecture Pattern

Feature-first Clean Architecture: controllers are delivery adapters and domain
policies contain use-case rules; entities remain under `models`.

## Rules

New backend behavior must land in the relevant feature folder. Legacy flat
controllers/domain modules remain compatibility surfaces during migration and
must not receive unrelated new behavior.

## Migration Status

The `trips`, `support`, `notifications`, and `files` bounded contexts have been
migrated first. Their old Rust module names remain exposed through `#[path]`
compatibility declarations so existing routes and integration tests continue to
compile. The remaining auth, dispatch, catalog, subscription, payment, and
administrative modules are next candidates for the same surgical migration.
`files` owns `file_objects` metadata, checksum/retention validation, and
`file_access_audit` signed URLs (`files.createUploadIntent`,
`files.completeUpload`, `files.createSignedAccess`).
