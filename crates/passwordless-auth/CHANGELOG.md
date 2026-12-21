---
type: Changelog
title: passwordless-auth changelog
description: Changes of the passwordless-auth crate, newest first.
tags: [rust, auth, changelog]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-21T21:06:49+09:00" }
---

# Changelog

## Unreleased

### Changed (security review 04, ticket 08)

- **Reserve, then compare (H1).** A proof is compared only on a `Reservation`,
  made by `sql::Reserve::reserved` from the row of the guarded
  `RESERVE_CODE_ATTEMPT` or `RESERVE_LINK_ATTEMPT` (`attempts = attempts + 1 …
  attempts < attempt_limit … RETURNING`, with a random marker). `evaluate(keys,
  reservation, now)` consumes it and returns `Verdict::Proven` or one
  `Verdict::Refused`. At most `attempt_limit` proofs are compared per challenge,
  also on D1. Every presented proof uses an attempt, right or wrong.
- **Browser binding per challenge (M1).** `issue` also returns a `PendingSession`;
  the challenge row stores its SHA-256 (`session_digest`). The code reservation finds
  the row by it, so a code works only in the browser that asked. A link works in
  any browser through the confirm page: `reserve_link` needs the principal that
  the page showed (`sql::select_link_target`).
- **Session lifetime (L1).** No pending row in `browser_sessions`; the challenge is
  the pending session. The signed-in session expires when the host asks.
- **Send limits (L2, N2).** The send limit is step 1 of the issue batch
  (`sql::issue(record, &SendSubject, previous_pending, now)`); a refused send
  issues nothing. `SendLimits::new` takes five limits: per address and client
  (3/h, 10/day), per client (10/h, 50/day), different clients per address
  (3/day). Only the same browser's previous challenge is superseded.
- **Housekeeping (L3).** `sql::prune` returns four statements; it also deletes
  expired and retired sessions and their authentication causes.
- The redeem batch has three statements (claim, session, cause) and no revision
  guard; `CONSUME_CHALLENGE` returns `principal, expires_at`.
- Removed: `Transition`, `Refusal`, `Proof`, `ChallengeRecord::restore` and the
  revision, attempts and consumed getters, `sql::SELECT_CHALLENGE`,
  `RECORD_WRONG_ATTEMPT`, `INSERT_BROWSER_SESSION`, `RETIRE_BROWSER_SESSION` and
  their builders, and the standalone `sql::record_send`. A host can no longer
  read digests without reserving.

### Added (ticket 08)

- `session_digest` (SHA-256 of a cookie token) and `csrf_matches` (constant-time
  CSRF check with `subtle`).
- Tests: a D1 model with 1 000 interleaved requests and 24 seeded interleavings;
  contract scans (only a reservation counts an attempt or returns a digest).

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
