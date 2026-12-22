---
type: Ticket
title: "16 — api-tokens: make, check, list and revoke API keys"
description: A crate for API keys with a readable prefix, stored only as a digest, with the D1 and SQLite storage contract.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["05"]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-22T10:07:01+09:00" }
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

- [x] Tests for two `Replace` calls at the same time (one active token stays), revoke against use, revoke of the token of another principal, a token of another app, import twice, every malformed shape
- [x] No secret, digest, email address or bound value in `Debug` or in an error
- [x] Every gate of the map passes (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs on every public item)
- [x] README with numbered steps for a Worker with D1, "What the host must do itself" and "Risks you accept"; CHANGELOG; the crate is in the CI list for wasm32, in the root README and in `crates/PROVENANCE.md`
- [x] `## Outcome` written: what was built, what was measured, what stays open

## Outcome

**Built.** The crate `crates/api-tokens` and the example `examples/api-tokens-sqlite`.

- `TokenFormat::new(prefix)` (1 to 32 bytes of `a`–`z`, `0`–`9`, `_`), `generate`
  (24 bytes of `getrandom`, base64url, 32 characters), `parse` (length first, then
  prefix and alphabet, then SHA-256 of the full text), `hint`, `from_headers`
  (`Authorization: Bearer` in any case with `1*SP`, and `X-API-Key`; two different
  tokens: `TwoTokens`; another scheme alone: no token).
- `NewToken` (`reveal` only), `PresentedToken`, `TokenDigest::from_hex` (exactly 64
  lower-case hex characters), `Hint`, `sql::Statement`, `sql::Value`,
  `sql::ActiveToken`, `sql::FoundRow`: no `Debug`; six `compile_fail` doctests pin it.
  `Error` has no data.
- `sql`: `SCHEMA`, `create` (`AtMost(n)`: the count is in the `WHERE` of the insert;
  `Replace`: one batch, revoke then insert), `find_active` and `FindActive::accepted`
  (`subtle` compare of the stored digest), `touch` (one guarded `UPDATE`, skipped by the
  crate inside the `TouchInterval`, default one hour), `list`, `revoke` (id, app and
  principal), `revoke_all`, `import` (`ON CONFLICT(digest) DO NOTHING`). Times in Unix
  seconds below 10^11; ids below 2^53.

**Measured.**

- 27 unit tests, 6 doctests and 14 tests on real SQLite (two connections to one file)
  pass. 23 mutations of the guards (replace without revoke, limit loosened, revoke
  without principal, touch without its guards, find without app or with revoked rows,
  import that overwrites or has no conflict clause, alphabet or length unchecked, no
  compare after lookup, milliseconds accepted, two tokens accepted) each make a test
  fail. A redundant length check before `subtle` survives, because `subtle` also
  refuses slices of different length.
- Gates: `cargo fmt --check`, clippy native with all features, clippy wasm32 with the
  crate added to the CI list, `cargo test --workspace --all-features --locked` (296
  passed), `cargo audit`, `cargo deny check`, `cargo doc` with `-D warnings`: all pass.
  Every file of the ticket is under 300 lines.
- Wasm size: a `cdylib` that calls every builder is 64 KB raw, 23 KB gzip (release, LTO,
  no `wasm-opt`). Most of it is `std` formatting and allocation.

**Open.**

- CPU time and size inside a deployed Worker are not measured; the crate is not in
  `examples/worker-starter`.
- Not verified on D1 itself: the SQL ran on the SQLite of SQLx. `INSERT … SELECT …
  WHERE … RETURNING` and `ON CONFLICT … DO NOTHING RETURNING` need SQLite 3.35 or later.
  The D1 documentation confirms that a batch commits or rolls back as one unit and that
  a `Uint8Array` binds as a BLOB.
- The prefix of the first consumer works with `TokenFormat::new` (its tokens have the
  same shape and digest rule); an import with its real data is not tried.
- Review by a fresh agent (map gate) is ticket 19.
