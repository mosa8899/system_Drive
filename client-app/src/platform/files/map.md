# map.md — client-app/src/platform/files

## Overview
Client file-upload adapters bridge file selection to the backend's signed-intent object-storage policy without exposing raw keys.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `SystemDrive_ClientFileUpload_IntentAdapter.ts` | sha256, intent, PUT, complete, and signed-access helpers |
| `map.md` | module ownership |
