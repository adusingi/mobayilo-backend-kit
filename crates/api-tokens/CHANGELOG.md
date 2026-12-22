---
type: Changelog
title: api-tokens changelog
description: Changes of the api-tokens crate, newest first.
tags: [rust, auth, api-keys, changelog]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T17:18:03+09:00" }
---

# Changelog

## 0.3.0 — unreleased (ticket 20)

### Changed (breaking)

- **The replace is guarded.** `CreateMode::Replace` is now
  `CreateMode::Replace { newest_seen: Option<i64> }`: the id of the newest active
  token that the owner saw, or `None` when the page showed no active token. The batch
  is `[INSERT_REPLACING_TOKEN, REVOKE_REPLACED_TOKENS]`: the insert happens only while
  the newest active token is still `newest_seen`, and the revoke changes only tokens
  older than the new one, only when the insert happened. Else nothing is stored and
  nothing is revoked. Before, of two replaces at the same time both returned a token
  and one of the two was revoked at once.
- **The id is in the result of the first statement** for both modes (it was the last
  for the replace). `CreateMode::AtMost` is unchanged.
- New constants `INSERT_REPLACING_TOKEN` and `REVOKE_REPLACED_TOKENS`.
  `REVOKE_PRINCIPAL_TOKENS` is unchanged; it is no longer part of the replace.
  No schema change.

### Upgrade from 0.2.0

1. Where the host builds `CreateMode::Replace`, pass `newest_seen`: the `id` of the
   first row of `sql::list` with `revoked_at` `NULL`, as the page showed it (for
   example a hidden form field), or `None` when it showed no active token.
2. Read the `id` from the rows of result 0 of the batch, not the last result.
3. No row: the keys changed since the page was shown. Store nothing, show no token,
   and show the list again ("Your keys changed. Check them and try again.").

## 0.2.0 — 2026-12-22

First version (ticket 16).

### Added

- `TokenFormat::new(prefix)`, `generate` (the prefix and 32 base64url characters from
  24 random bytes), `parse` (exact shape, length first) and `hint` (for an import).
- `TokenFormat::from_headers`: `Authorization: Bearer` and `X-API-Key`; two different
  tokens are `Error::TwoTokens`.
- `NewToken` (shown once with `reveal`), `PresentedToken`, `TokenDigest::from_hex`
  (64 lower-case hexadecimal characters), `Hint`. None of them has `Debug`.
- `sql`: `SCHEMA` (table `api_tokens`), `create` with `CreateMode::AtMost` (one
  statement) or `CreateMode::Replace` (one batch), `find_active` and
  `FindActive::accepted` (constant-time compare of the stored digest), `touch` with
  `TouchInterval` (default one hour), `list`, `revoke` (id and principal),
  `revoke_all`, `import` (`ON CONFLICT(digest) DO NOTHING`).
- Example `examples/api-tokens-sqlite`: every statement on real SQLite as separate
  units, with interleaved requests.

### Fixed (review 19a, before the first release)

- README: the principal must be one canonical value (an opaque user id, or the trimmed
  lower-case email address), because the crate compares it byte for byte.
- README: what to do after an unknown outcome of a create (never show the token, do
  not retry with a new token, let the owner revoke the unnamed key from the list).
- README: an imported token works only with the exact shape (the prefix and exactly 32
  base64url characters); the import maps old principals to the canonical one and takes
  only active rows.
- `examples/api-tokens-sqlite`: a test of the digest `CHECK` of `SCHEMA` (a 32-byte
  BLOB only).
