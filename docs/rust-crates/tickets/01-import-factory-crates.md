---
type: Ticket
title: "01 — Import the software-factory crates"
description: Join the software-factory crate lines into one Cargo workspace under crates/ and prove that they build and pass tests, native and wasm32.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: []
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-21T20:00:56+09:00" }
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

- [x] `cargo test --workspace` result recorded (pass or the exact failures)
- [x] `cargo build --target wasm32-unknown-unknown` result recorded for each library crate with default features
- [x] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo audit`, `cargo deny check` results recorded
- [x] A report in this ticket under `## Outcome`: per crate — lines, tests, dependencies, wasm result, files over 300 lines, findings

## Outcome

Imported on branch `feat/rust-crates-import`. Sources, commits and file hashes are in
[`crates/PROVENANCE.md`](../../../crates/PROVENANCE.md). Toolchain: rustc 1.99.1 on
aarch64-apple-darwin.

### What was imported and what was not

- `crates/`: `mail-delivery`, `passwordless-auth`, `passwordless-email`, `stripe-protocol`,
  `subscription-payments`, `topup-payments`. `examples/passwordless-sqlite`. All byte for
  byte, Stripe crates from `fda84bb`.
- Not imported: `google-signin` (D4). **`docs/AUTHENTICATION.md` and
  `docs/MAIL-DELIVERY.md` were not imported**: both hold absolute paths of the owner's
  machine (`/Users/...`) and factory process notes (worker, root, handoff, build cache).
  `AUTHENTICATION.md` also documents `google-signin`. They also use OKF v0.1
  `timestamp` frontmatter with `type: Guide`. Tickets 02, 03 and 06 must write new docs.
- Manifest changes: each of the 7 member manifests gets `[lints] workspace = true` (3
  lines at the end). No path change was necessary.
- `Cargo.lock`: a fresh resolve fails (`serde = "=1.0.229"` is yanked). The lock is seeded
  from the MAIL and AUTH source locks; then Cargo resolved it. All pins match the sources.

### Command results

| Command | Result |
| --- | --- |
| `cargo test --workspace` | **Pass.** 45 tests, 0 failed. 369 `missing_docs` warnings, 1 `unused variable: hook` warning. |
| `cargo test -p mail-delivery --features native` (extra) | **Pass.** 5 tests, with the local TLS fixture (needs `python3`). |
| `cargo build -p <crate> --target wasm32-unknown-unknown` | **Pass** for 5 of 6 libraries. **Fail** for `passwordless-auth`: `getrandom 0.2.17` (via `ring`) — "the wasm*-unknown-unknown targets are not supported by default, you may need to enable the "js" feature". |
| `cargo fmt --check` | **Pass.** |
| `cargo clippy --all-targets -- -D warnings` | **Fail.** `missing_docs` stops the libraries (369 items). With `-A missing_docs` (diagnostic only): 125 `unwrap_used`/`expect_used` errors, all in tests, test modules and examples; in library code only `examples/passwordless-sqlite/src/lib.rs`: `unused variable: hook` (line 214) and `chunks_exact_to_as_chunks` (line 509). |
| `cargo audit` | **Fail.** 5 vulnerabilities: RUSTSEC-2026-0649, -0650, -0659 (`serde_json 1.0.154`, fix ≥ 1.0.157); RUSTSEC-2026-0592 (`url 2.5.8`, fix ≥ 2.5.9); RUSTSEC-2026-0459 (`libsqlite3-sys 0.37.0`, fix ≥ 0.39.0, example only). Yanked: `serde`, `serde_core`, `serde_derive` 1.0.229, `pin-project-lite` 0.2.17. |
| `cargo deny check` | **Fail.** No `deny.toml` exists, so no policy; no policy was invented. advisories FAILED (same 5), licenses FAILED (default allow list is empty: 128 rejected; the 7 members have no `license` field), bans ok (duplicates `hashbrown`, `syn`, `windows-sys`), sources ok. The repository has no `LICENSE` file; the npm packages say MIT. |

### Per crate

| Crate | Lines `.rs` (src / all) | Tests | Direct dependencies | wasm32 | Files over 300 lines |
| --- | --- | --- | --- | --- | --- |
| `mail-delivery` | 1122 / 1167 | 4 (+1 `native`) | serde, serde_json, sha2; optional reqwest, tokio; dev: passwordless-email, tokio | pass | `src/native.rs` 592, `src/lib.rs` 530 |
| `passwordless-auth` | 750 / 750 | 4 | ring, subtle | **fail** (getrandom) | `src/lib.rs` 750 |
| `passwordless-email` | 305 / 334 | 5 | url | pass | `src/lib.rs` 305 |
| `stripe-protocol` | 767 / 1054 | 6 | hmac, serde_json, serde_urlencoded, sha2 | pass | `src/lib.rs` 767 |
| `subscription-payments` | 725 / 1559 | 13 | serde_json, serde_urlencoded, stripe-protocol; dev: hmac, sha2 | pass | `src/lib.rs` 725, `tests/public_contract.rs` 657 |
| `topup-payments` | 440 / 1196 | 5 | stripe-protocol; dev: hmac, serde_json, sha2 | pass | `src/lib.rs` 440, `examples/sqlite_fixture_generator.rs` 517 |
| `passwordless-sqlite` (example) | 905 / 905 | 8 | passwordless-auth, ring, sqlx; dev: tokio | n/a (native) | `src/lib.rs` 905 |

### Findings (not fixed here)

- **mail-delivery:** the endpoint is fixed to `https://cpaas.zoho.com/v1.1/email`
  (`PROVIDER_ENDPOINT`, `native.rs` `API_HOST`), not configurable; D2 wants
  `api.zeptomail.com` and configuration (ticket 02). 27 items without docs.
- **passwordless-auth:** `DEFAULT_ATTEMPTS = 12`; D3 says 5. No wasm32 build (ticket 03).
  No integration tests directory. 32 items without docs.
- **stripe-protocol, topup-payments:** product name `mobayilo` in tests and in the
  `sqlite_fixture_generator` example (`mobayilo_application`, `mobayilo_calling_500`);
  D7 says no product names in the crates. 75 and 89 items without docs. The Stripe crates
  have no ticket in this map yet.
- **subscription-payments:** 125 items without docs. Test file of 657 lines.
- **passwordless-sqlite:** unused `hook` parameter (line 214) looks like a test hook that
  production code ignores; review it in ticket 04. Depends on vulnerable `libsqlite3-sys`.
- **All:** pinned `serde_json 1.0.154` and `url 2.5.8` have advisories; `serde 1.0.229` is
  yanked. No crate has `license`, README or CHANGELOG. `passwordless-email` and
  `mail-delivery` set `#![forbid(unsafe_code)]` in source; the others rely on the new
  workspace lint.
