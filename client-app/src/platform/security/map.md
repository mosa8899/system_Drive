# map.md — client-app/src/platform/security

## Overview

Security adapters bridge the React application to Tauri Stronghold without
exposing tokens to browser storage.

## Single Responsibility Registry

| file | responsibility |
| --- | --- |
| `SystemDrive_TauriStrongholdSecureSession_Storage.ts` | Stronghold-backed session persistence |
| `SystemDrive_CustomerApplication_RuntimeConfiguration.ts` | validated runtime configuration |

## Rules

This layer stores credentials only through Stronghold and does not make domain
decisions.
