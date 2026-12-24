## What changed

<!-- Describe the change and why it is needed. -->

## Where

<!-- List the affected apps/components/files. -->

## How it was tested

<!-- Exact commands run and their results. Do not claim unrun checks. -->

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] `npm ci --prefix shared && npm run build --prefix shared`
- [ ] `npm run typecheck --prefix <app>` and `npm run build --prefix <app>` for affected apps

## Architecture and safety checklist

- [ ] No commission or platform custody of ride fares was introduced.
- [ ] Authorization and validation are enforced in the Rust backend, not only in the UI.
- [ ] New behavior has automated tests (happy path, authorization, invalid input/state, idempotency/concurrency where applicable).
- [ ] No secrets, real credentials, or production data were committed.
- [ ] Documentation was updated in English (Arabic translation added where useful).
