# map.md — client-app/src/features/authentication

## Overview

Customer authentication contains the login entry surface and authentication-only
form state. Secure token persistence remains in the platform layer.

## Single Responsibility Registry

| file | responsibility |
| --- | --- |
| `SystemDrive_CustomerAuthentication_Screen.tsx` | customer login form and authenticated callback |

## Rules

The feature calls the injected typed transport and never stores tokens in browser
storage or implements refresh logic.
