---
type: Ticket
title: "01 — Import the software-factory crates"
description: Join the software-factory crate lines into one Cargo workspace under crates/ and prove that they build and pass tests, native and wasm32.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: []
generated: { by: "claude-code/claude-fable-5-2", at: "2026-12-21T19:56:00+09:00" }
---

# 01 — Import the software-factory crates

Part of [the map](../map.md).

## Scope

- Sources (read-only), under `<software-factory>/.factory-manager/`:
  - `SHARED-SUBSCRIPTION-001/workspace` at `fda84bb`: `passwordless-email`, `stripe-protocol`, `topup-payments`, `subscription-payments`.
  - `SHARED-AUTH-001/workspace` at `f0f07d6`: `passwordless-auth`, `examples/passwordless-sqlite`, `docs/AUTHENTICATION.md`. Do not import `google-signin` (map D4).
  - `SHARED-MAIL-001/workspace` at `84f9b82`: `mail-delivery`, `docs/MAIL-DELIVERY.md`.
- Create a Cargo workspace at the repository root (`Cargo.toml`, `Cargo.lock`, `crates/`, `examples/`) beside the pnpm workspace. Add `target/` to `.gitignore`.
- Import the sources unchanged. Where the AUTH and MAIL lines carry older copies of the Stripe crates, the `fda84bb` copy wins.
- Workspace lints as in the owner's other Rust repositories: `unsafe_code = "forbid"`, `missing_docs = "warn"`, clippy `unwrap_used` and `expect_used` = warn.
- Write `crates/PROVENANCE.md` (OKF v0.3): for each crate, the source workspace, commit and the SHA-256 of each imported file.
- No behaviour change in this ticket. Report problems; do not fix them here.

## Done when

- [ ] `cargo test --workspace` result recorded (pass or the exact failures)
- [ ] `cargo build --target wasm32-unknown-unknown` result recorded for each library crate with default features
- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo audit`, `cargo deny check` results recorded
- [ ] A report in this ticket under `## Outcome`: per crate — lines, tests, dependencies, wasm result, files over 300 lines, findings
