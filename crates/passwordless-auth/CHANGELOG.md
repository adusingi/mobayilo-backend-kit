---
type: Changelog
title: passwordless-auth changelog
description: Changes of the passwordless-auth crate, newest first.
tags: [rust, auth, changelog]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-21T20:36:42+09:00" }
---

# Changelog

## Unreleased

### Changed

- Crypto moved from `ring` to RustCrypto (`hkdf`, `hmac`, `sha2`) and `getrandom`.
  The crate builds for `wasm32-unknown-unknown` with no consumer action. For the
  same inputs and the same salt the digests are identical (known-answer test).
- **Output change:** the HKDF salt is now `passwordless-auth.v1` (was a value with a
  product name). Digests made before this change do not verify. No application used
  the crate. The salt is frozen from the first release tag.
- `DEFAULT_ATTEMPTS` is 5 (was 12), per map decision D3.

### Added

- `sql`: the D1 and SQLite storage contract — schema, issue batch, guarded
  wrong-attempt `UPDATE`, the four-statement redeem batch with the browser
  binding, signed-in session lookup, send log, housekeeping.
- `SendLimits`, `SendDecision`, `SendRefusal`: fail-closed limits per address and
  per client, per hour and per day; `ChallengeKeys::limit_subject` for keyed
  digests of the address and the client.
- Tests: five attempts, expiry boundary, unbiased code sampling, limiter failure,
  parameter count of every statement.
