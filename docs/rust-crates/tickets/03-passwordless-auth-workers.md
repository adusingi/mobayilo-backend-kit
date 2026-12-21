---
type: Ticket
title: "03 — passwordless-auth for Workers"
description: Make passwordless-auth build and run on Cloudflare Workers with a D1 and SQLite storage contract.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["07"]
generated: { by: "claude-code/claude-fable-5-2", at: "2026-12-21T19:56:00+09:00" }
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

- [ ] Race tests: two parallel uses of one code or link give exactly one session
- [ ] Builds and tests for native and wasm32
- [ ] README with the integration steps for a Worker
- [ ] All quality gates of the map pass
