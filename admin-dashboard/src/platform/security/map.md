# map.md — admin-dashboard/src/platform/security

## Overview

Security adapters load explicit runtime configuration and persist the one admin
session inside Tauri Stronghold.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `SystemDrive_AdminApplication_RuntimeConfiguration.ts` | mandatory API and vault configuration |
| `SystemDrive_AdminStrongholdSecureSession_Storage.ts` | Stronghold session persistence |

## Rules

Browser storage and raw token logging are forbidden.
