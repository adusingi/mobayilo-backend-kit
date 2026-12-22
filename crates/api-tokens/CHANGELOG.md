---
type: Changelog
title: api-tokens changelog
description: Changes of the api-tokens crate, newest first.
tags: [rust, auth, api-keys, changelog]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T10:03:06+09:00" }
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
