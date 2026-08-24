# map.md — admin-dashboard/src/features/authentication

## Overview

The authentication feature provides an admin-only login boundary and delegates
token persistence to the platform Stronghold adapter.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `SystemDrive_AdminAuthentication_LoginScreen.tsx` | login form and server error rendering |

## Rules

Only `admin`, `super_admin`, `analyst`, `support_agent`, and `fleet_operator`
sessions may enter the dashboard; permission decisions remain server-side.
