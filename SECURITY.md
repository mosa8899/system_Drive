# Security Policy

## Reporting a vulnerability

Please do **not** open a public issue for security vulnerabilities.

Use GitHub's private vulnerability reporting:

**<https://github.com/mosa8899/darb/security/advisories/new>**

Include:

- A description of the issue and its impact
- Steps to reproduce or a proof of concept
- Affected component and, when possible, the commit hash
- Whether sensitive data could be exposed
- Any suggested fix

You should receive an initial response as soon as reasonably possible. Please
give the maintainer time to confirm and fix the issue before public disclosure.

## Supported versions

Darb is currently pre-release. Security fixes are made on `main`; there are no
long-term-support release lines yet.

## Security model

- Passwords are hashed with Argon2id; authentication uses JWTs with a
  server-side `token_version` for global session revocation.
- Authorization is enforced by the Rust backend, including the administrative
  permissions bitmask. Client-side UI checks are convenience only.
- The platform never takes custody of ride fares. `commission_rate` and
  `platform_collected_amount` are constrained to zero.
- Trip chat is encrypted at rest with AES-256-GCM.
- Secrets belong in environment variables (JWT secret, chat encryption key,
  SMTP credentials, admin bootstrap credentials). Never commit them.

## Pre-release caution

Darb is under active development and has not completed an independent security
audit. Do not deploy it with real personal or payment data without your own
security review and hardening.
