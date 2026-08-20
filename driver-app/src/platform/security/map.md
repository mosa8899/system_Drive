# map.md — driver-app/src/platform/security

## Overview

Security adapters provide Stronghold-backed session storage and validated driver
runtime configuration.

## Single Responsibility Registry

| file | responsibility |
| --- | --- |
| `SystemDrive_TauriStrongholdSecureSession_Storage.ts` | Stronghold-backed session persistence |
| `SystemDrive_DriverApplication_RuntimeConfiguration.ts` | validated runtime configuration |

## Rules

Tokens never enter browser storage or route state.
