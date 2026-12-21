---
type: Ticket
title: "03 — passwordless-auth for Workers"
description: Make passwordless-auth build and run on Cloudflare Workers with a D1 and SQLite storage contract.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["07"]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-21T20:37:06+09:00" }
---

# 03 — passwordless-auth for Workers

Part of [the map](../map.md).

## Scope

- The crate builds for `wasm32-unknown-unknown`. Compare the two paths and record the choice: `ring` with the `wasm32_unknown_unknown_js` feature (mobayilo-agency decision D-17) or RustCrypto (`sha2`, `hmac`, `subtle`, `getrandom`) as in `mobayilo-agency/crates/agency-web/src/crypto.rs`.
- Defaults to map D3: 6-digit code without modulo bias, 10 minutes, 5 attempts, single use, code valid only with the browser-held secret, keyed digests only.
- Storage contract for D1 and SQLite: one guarded `UPDATE … RETURNING` (or one D1 batch) that consumes the challenge and creates the session. Reference: `mobayilo-agency/crates/agency-web/src/challenge.rs`. Provide the SQL and a SQLite test kit; no hidden storage trait that allows a read-then-write.
- Sign-in email limits per address and per client, fail closed.
- `KEY_SALT` in `keys.rs` holds a product name (`mobayilo.passwordless-auth.v1`). No application uses this crate yet, so change it to a neutral value now (`passwordless-auth.v1`) and state in the README that the value is frozen from the first release tag.
- `DEFAULT_ATTEMPTS` is 12 today; map D3 says 5.

## Done when

- [x] Race tests: two parallel uses of one code or link give exactly one session
- [x] Builds and tests for native and wasm32
- [x] README with the integration steps for a Worker
- [x] All quality gates of the map pass

## Outcome

**Crypto path: B, RustCrypto.** `hkdf` 0.12, `hmac` 0.12, `sha2` 0.10, `subtle` 2.6 and
`getrandom` 0.4. The crate enables `getrandom/wasm_js` only for
`cfg(all(target_arch = "wasm32", target_os = "unknown"))`, so a Worker consumer has
nothing to configure (getrandom 0.4 needs no `--cfg` flag). Path A (`ring` with
`wasm32_unknown_unknown_js`) was rejected: the consumer must enable a feature of a
transitive crate, and `ring` compiles C and assembly, so a wasm build also needs a
clang with the wasm target. RustCrypto is pure Rust, audited and already used by the
other crates of the workspace. The getrandom README warns libraries against
`wasm_js`, because it breaks non-JS wasm hosts; this crate targets JS hosts
(Workers), and the limit is stated in the README. A known-answer test, computed
independently with the Python standard library, gives the same digests with `ring`
(before) and RustCrypto (after). A smoke module ran `issue` and `evaluate` in Node
through `wasm-bindgen` (about 60 KB of wasm).

**Output changes (explicit).** `KEY_SALT` is now `passwordless-auth.v1`, so digests
differ from the imported version; frozen from the first release tag (README).
`DEFAULT_ATTEMPTS` is 5. Code sampling is unchanged (it was already unbiased).

**Storage contract.** `passwordless_auth::sql` has the schema and every statement as a
constant with numbered parameters, and functions that return each statement with its
parameters: issue batch (supersede older pending challenges, insert), guarded
wrong-attempt `UPDATE … RETURNING`, and redeem as four statements for ONE D1 batch or
SQLite transaction: the guarded claim (`revision`, `consumed_at IS NULL`,
`expires_at > ?`, `attempts < attempt_limit`, browser binding, `RETURNING`), then the
session insert, the authentication cause and the retirement, which select the claim
through `claim_digest`. No storage trait. The example runs every statement on real
SQLite, and `run_batch` emulates a D1 batch.

**Send limits.** `SendLimits` (defaults 3/h and 10/day per address, 10/h and 50/day per
client) with one guarded `INSERT` and `decide`, which refuses on every error. The send
log holds keyed digests only.

**Tests.** passwordless-auth 4 → 16, passwordless-sqlite 8 → 19, workspace 45 → 68.
All existing tests kept. New: five attempts then dead (pure and SQLite), expiry
boundary, unbiased sampling and leading zeros, D1-style batch races (code + link),
stale batch, eight-way race, another browser refused, supersession, token digests
only, limits per address and client, parallel sends, limiter fail closed.

**Gates.** fmt, clippy (workspace, all targets, all features), clippy wasm32 and wasm32
release build, tests, `cargo audit`, `cargo deny check`: all pass. No file over 300
lines. Wasm CPU time on a Worker is left to ticket 05.

**For the security review (04).** The `D1` adapter in the README is a sketch, not
compiled here. Derived HMAC keys are not zeroized on drop. Pending and signed-in
sessions share one table (`authenticated_at` tells them apart). The signed-in session
cannot outlive the pending session (`min` of the two expiries).
