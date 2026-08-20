# map.md — driver-app/src/platform/files

## Overview
Driver file-upload adapters hide checksum computation, intent lifecycle, and signed-access auditing behind typed helpers.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `SystemDrive_DriverFileUpload_IntentAdapter.ts` | sha256, intent, PUT, complete, and signed-access |
| `map.md` | module ownership |
