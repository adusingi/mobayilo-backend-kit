---
type: Changelog
title: api-tokens changelog
description: Changes of the api-tokens crate, newest first.
tags: [rust, auth, api-keys, changelog]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T10:33:26+09:00" }
---

# Changelog

## Unreleased (planned for 0.2.0)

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
