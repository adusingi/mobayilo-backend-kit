---
type: Ticket
title: "07 — Workspace baseline: dependencies, lints, licence, public-repo hygiene"
description: Make the imported workspace pass every mechanical gate before feature work starts.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["01"]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-21T20:21:00+09:00" }
---

# 07 — Workspace baseline: dependencies, lints, licence, public-repo hygiene

Part of [the map](../map.md). Ticket 01 imported the crates unchanged and recorded what fails. This ticket makes the mechanical gates pass with no change of behaviour. Tickets 02 and 03 start after it.

## Scope

- **Dependencies.** Move shared versions to `[workspace.dependencies]`. Replace the yanked and vulnerable pins (serde 1.0.229, serde_json 1.0.154, url 2.5.8, libsqlite3-sys 0.37.0, pin-project-lite 0.2.17) with current fixed releases. Use caret requirements with the committed `Cargo.lock` (a library must not force exact pins on its consumers). `cargo audit` clean.
- **cargo deny.** Add `deny.toml`: advisories deny; licences allow-list (MIT, Apache-2.0, BSD-2/3-Clause, ISC, Unicode-3.0, Zlib, CC0-1.0, MPL-2.0 only if a dependency needs it — list what you add and why); bans: warn on duplicate versions; sources: crates.io only.
- **Licence.** `license = "MIT"` in `[workspace.package]`, inherited by every crate (the npm packages of this repository are MIT). Do not add a LICENSE file: the owner decides that.
  - **Owner decision (2026-12-21, during the ticket):** `license = "Apache-2.0"` instead, and the standard Apache License 2.0 text as `crates/LICENSE`. The npm packages stay MIT; no root LICENSE.
- **Lints.** `cargo clippy --all-targets -- -D warnings` passes for native, and for wasm32 on the crates that build there. Write real documentation for every public item (no blanket `allow(missing_docs)`). In tests and examples, `unwrap`/`expect` may be allowed with one `#![allow]` per test file and a reason. Fix the unused `hook` parameter and the `chunks_exact` lint in `examples/passwordless-sqlite`: first find out what `hook` was for and say so in the report.
- **Files under 300 lines.** Split the 10 long files along clear responsibilities (hard limit 500). Public API and behaviour stay the same; tests must pass unchanged except for import paths.
- **Public-repo hygiene (map D7).** Replace product names in tests, fixtures and examples (`mobayilo_application`, `mobayilo_calling_500` and others) with neutral ones (`example_app`, `credit_pack_500`). No absolute local paths anywhere.
- **Toolchain.** `rust-toolchain.toml` and `rust-version` in the workspace; state the MSRV.
- Out of scope: the mail endpoint, the attempt limit, the wasm build of passwordless-auth, READMEs (tickets 02, 03, 05).

## Done when

- [x] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `cargo test -p mail-delivery --features native`, `cargo audit`, `cargo deny check` all pass
- [x] The same number of tests passes as in ticket 01 (45 + 5), none removed or weakened
- [x] No source file over 300 lines, or each exception is listed with its reason
- [x] `crates/PROVENANCE.md` notes that the files now differ from the imported hashes and names the import commit (`a2f0818`) as the reference
- [x] `## Outcome` written

## Outcome

Done on branch `feat/rust-crates-baseline`, 14 local commits after `f09cbbd`, the last one this report.
Toolchain: rustc 1.99.1 on aarch64-apple-darwin.

### Gates

| Command | Result |
| --- | --- |
| `cargo fmt --check` | Pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | Pass |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Pass (includes `mail-delivery/native`) |
| `cargo clippy -p <crate> --target wasm32-unknown-unknown --lib -- -D warnings` | Pass for the 5 crates that build on wasm32. `--all-targets` also passes for all but `mail-delivery`, whose dev-dependency tokio `rt-multi-thread` does not build on wasm32 (its tests run native only). |
| `cargo test --workspace` | Pass: 45 tests, the same 45 test names as at import |
| `cargo test -p mail-delivery --features native` | Pass: 5 tests |
| `cargo audit` | Pass: no advisory, no yanked crate |
| `cargo deny check` | Pass: advisories, bans, licences, sources ok (duplicate versions are warnings) |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features` | Pass (extra check) |

No test was removed, skipped, ignored or weakened: the sorted list of `assert` lines
is the same as before the ticket.

### Dependencies (before → after)

All versions are now in `[workspace.dependencies]` as caret requirements; `Cargo.lock`
pins them.

| Crate | Before | After | Why |
| --- | --- | --- | --- |
| serde (+ serde_core, serde_derive) | =1.0.229 | 1.0.230 | 1.0.229 yanked |
| serde_json | =1.0.154 | 1.0.157 | RUSTSEC-2026-0649, -0650, -0659 |
| url | =2.5.8 | 2.5.9 | RUSTSEC-2026-0592 |
| pin-project-lite (lock) | 0.2.17 | 0.2.19 | yanked |
| sqlx (example) | =0.9.0 | 0.9.1 | current patch |
| libsqlite3-sys (lock, example) | 0.37.0 | 0.40.0 | RUSTSEC-2026-0459; sqlx 0.9.1 accepts `>=0.30.1, <0.41` |
| tokio | =1.54.1 | 1.55.0 | current patch |
| hmac, sha2, ring, subtle, reqwest, serde_urlencoded | exact pins | same versions, caret | no advisory; `hmac 0.13` / `sha2 0.11` are API breaks, left for later |

sqlx 0.9.1 brings `sha2 0.11` beside our `sha2 0.10` (duplicate warning only).

### deny.toml licence allow-list

- `Apache-2.0`: this workspace (owner decision), ring, most dual-licensed dependencies.
- `MIT`: most dual-licensed dependencies, libsqlite3-sys.
- `ISC`: ring (`Apache-2.0 AND ISC`), untrusted.
- `BSD-3-Clause`: subtle.
- `Unicode-3.0`: unicode-ident and the icu crates (via url/idna).
- `Zlib`: foldhash (via hashbrown, sqlx in the example).
- `CDLA-Permissive-2.0`: webpki-roots (Mozilla root certificates, a data licence), needed by reqwest/rustls in `mail-delivery/native`.

BSD-2-Clause, CC0-1.0 and MPL-2.0 are not listed: no dependency needs them. Other
settings: yanked = deny, multiple versions = warn, wildcards = deny, crates.io only.

### Licence, toolchain, MSRV

`[workspace.package]`: `license = "Apache-2.0"`, `rust-version = "1.99"`, edition 2024,
`publish = false`, repository URL; each member inherits them and has a one-line
`description`. `crates/LICENSE` is the standard Apache License 2.0 text (SHA-256
`cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30`, same as apache.org
`LICENSE-2.0.txt`). It does not sit above `examples/passwordless-sqlite`, which still
declares Apache-2.0 in its manifest. `rust-toolchain.toml` pins 1.99.1 with rustfmt,
clippy and the wasm32 target. **MSRV: 1.99**, the only tested toolchain (sqlx needs at
least 1.94 and edition 2024 needs 1.85; lower versions are not tested).

### Per crate

Every public item has a doc comment; security items state their guarantee. Tests and
examples have one `#![allow(clippy::unwrap_used/expect_used, reason = ...)]` per file.
Public APIs are unchanged and re-exported from each crate root; new fields are at most
`pub(crate)`.

- **mail-delivery:** `lib.rs` 530 → `request`, `response`, `mailbox`, `tests`;
  `native.rs` 592 → `native.rs`, `native/tests.rs`, `native/tests/peer.rs`.
  `API_HOST` is `#[cfg(test)]` (dead code in a native build).
  `ProviderRequestId.0` is `pub(crate)` for the tests.
- **passwordless-auth:** `lib.rs` 750 → `keys`, `record`, `issue`, `evaluate`, `tests`.
  `issue()` reads the policy through its accessors. `ChallengeKeys` and
  `ChallengeRecord` fields are `pub(crate)`.
- **passwordless-email:** unit tests moved to `src/tests.rs`; test brand `Café "Example"`.
- **stripe-protocol:** `lib.rs` 767 → `checkout`, `envelope`, `json`, `topup`,
  `topup_object`. `VerifiedEnvelope` fields are `pub(crate)`. Test key `example_app`.
- **subscription-payments:** `lib.rs` 725 → `fact`, `lifecycle`, `requests`,
  `checkout`, `fields`; `tests/public_contract.rs` 657 → `tests/public_contract/`
  (`main`, `requests`, `checkout`, `lifecycle`; same 13 tests). A doc link to the
  non-imported `docs/SUBSCRIPTION-PAYMENTS.md` is replaced by the precondition text.
  `dokomaps` → `app.example`, `example_grants_access`.
- **topup-payments:** `lib.rs` 440 → `purchase`, `decision`, `store`; example 517 →
  `examples/sqlite_fixture_generator/` (`main`, `fixture`, `emit`). Names: `example_app`,
  `other_app`, `credit_pack_500`, `event_pack_N`, `purchase_credit`. Payloads are signed
  at run time, so no stored signature changed. The example emits the same decisions
  (compared line by line, names aside).
- **passwordless-sqlite (example):** `lib.rs` 905 → `store`, `redeem`, `bearer`,
  `tests`, `tests/races`, `tests/rollback`. `decode_hex` uses `as_chunks::<2>()`.

### What `hook` is

`TestHook` is a fault-injection point of `redeem_inner`. `FailAfterConsumption` and
`FailAfterSessionInsert` make the transaction fail mid-way, so that
`failures_after_consumption_or_session_insert_roll_back_everything` proves the rollback.
`PauseBeforeCommit` lets `cancellation_before_commit_returns_no_bearer_and_this_run_rolls_back`
abort the task before commit. Outside tests the only variant is `None`, so the parameter
was unused. It is kept, and `#[cfg(not(test))] let TestHook::None = hook;` now says that.

### Files over 300 lines

None. The longest file is 296 lines (`crates/stripe-protocol/tests/public_contract.rs`).

### For ticket 04 (security review)

- `passwordless-auth` `KEY_SALT = b"mobayilo.passwordless-auth.v1"`: a product name in
  library code. Changing it changes every derived key and digest (a behaviour change),
  so it is left for 03/04.
- `stripe-protocol` does not check the ownership marker on `charge.refunded`;
  `topup-payments::decide` matches it by `payment_id` to the stored purchase.
- Signature verification does not stop replay inside the 300 s window; hosts must
  deduplicate on the event id (now documented).
- `passwordless-sqlite` stores the session token as unkeyed SHA-256 and the CSRF state
  raw.
- The libsqlite3-sys fix lives only in `Cargo.lock` (example crate).
- Not in scope here: `DEFAULT_ATTEMPTS = 12` and the wasm32 build of
  passwordless-auth (ticket 03), the fixed `cpaas.zoho.com` endpoint (ticket 02).

