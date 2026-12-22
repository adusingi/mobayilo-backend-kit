---
type: Ticket
title: "16 — api-tokens: make, check, list and revoke API keys"
description: A crate for API keys with a readable prefix, stored only as a digest, with the D1 and SQLite storage contract.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["05"]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-22T09:51:50+09:00" }
---

# 16 — api-tokens: make, check, list and revoke API keys

Part of [the map](../map.md).

## Scope

- `TokenFormat::new(prefix)`: for example `app_live_`. A new token is the prefix and 32 base64url characters from 24 random bytes (192 bits, `getrandom`). Any other shape is refused before a hash or a database lookup; the input length is bounded.
- Only the SHA-256 digest is stored. This is safe only for random tokens, and the README says so. Digest compare with `subtle` after the lookup.
- Reading the header: `Authorization: Bearer` and `X-API-Key`. Two different tokens in one request are refused.
- `sql` module in the style of `passwordless-auth`: constants, builders, `Statement` with parameters, `SCHEMA`. Tables hold app, principal, digest (32-byte BLOB, unique), display hint (prefix and first characters), name, created, last used, revoked. Time is in Unix seconds; milliseconds are refused.
  - Create with a limit of active tokens for one principal. `Replace`: revoke the active tokens and insert the new one in one batch.
  - Find an active token by app and digest. Touch "last used" with one guarded statement, at most once an hour (host setting).
  - List the tokens of a principal. Revoke by id **and** principal, so one account cannot revoke the token of another. Revoke all of a principal.
  - Import a digest that another system made with the same rule (SHA-256 of the full token text). A second run changes nothing. An import can leave a principal with more than one active token.
- The new token is shown once: a type with no `Debug`, `Display` or `Serialize`, and one method that reveals it.
- An example crate runs each statement on real SQLite as separate units, as on D1, with interleaved requests.

## Done when

- [ ] Tests for two `Replace` calls at the same time (one active token stays), revoke against use, revoke of the token of another principal, a token of another app, import twice, every malformed shape
- [ ] No secret, digest, email address or bound value in `Debug` or in an error
- [ ] Every gate of the map passes (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs on every public item)
- [ ] README with numbered steps for a Worker with D1, "What the host must do itself" and "Risks you accept"; CHANGELOG; the crate is in the CI list for wasm32, in the root README and in `crates/PROVENANCE.md`
- [ ] `## Outcome` written: what was built, what was measured, what stays open
