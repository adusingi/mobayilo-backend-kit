---
type: Changelog
title: api-tokens changelog
description: Changes of the api-tokens crate, newest first.
tags: [rust, auth, api-keys, changelog]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T19:21:52+09:00" }
---

# Changelog

## 0.7.0 — 2027-01-01

### Added

- **Permissions on a token** (ticket 29). `Permissions` is a checked set of names that the
  product chooses. `ActiveToken::allows(name)` and `ActiveToken::permissions()` read it,
  and `sql::set_permissions` (`SET_TOKEN_PERMISSIONS`) replaces it, by id and principal,
  on an active token only. There is no order and no wildcard: `write` does not include
  `read`. The README has the check before a tool of `agent-surface` runs; in a Worker,
  `Caller::answer` of `worker-host` does it.
- `sql::MIGRATION_0_7`: the column `permissions` for a database of 0.2.0 to 0.6.0.
- `ActiveToken::name()`: the name that the owner gave the token, so that a record of what an
  agent did can name it (ticket 30).
- New limits: `MAX_PERMISSIONS` (32) and `MAX_PERMISSION_BYTES` (64).

### Changed (breaking)

- **Schema:** the table has the new column `permissions`. Every token from before the
  migration has no permission.
- `sql::create` takes the permissions, after the name. In `CREATE_TOKEN` and
  `INSERT_REPLACING_TOKEN`, `?7` is now the permissions and `?8` the old `?7`.
- `FoundRow` has the new fields `permissions` and `name`. `FIND_ACTIVE_TOKEN` returns both
  columns, and `LIST_TOKENS` also returns `permissions`.

### How to update from 0.6.0

1. **Migrate first.** Add `sql::MIGRATION_0_7` as a new migration, and apply it before you
   deploy the new program. The old program works on the new table, but the new program
   does not work on the old one.
2. Give `&Permissions` to `sql::create`, and read the columns `permissions` and
   `name` into `FoundRow`. The program does not compile until you do both.
3. If each active token may do everything in your product, and this must stay so, you need
   nothing more: the crate refuses nothing by itself.
4. Else add the check of the README section "Permissions". From then on each old token
   gets a 403 until its owner gives it a permission: add a form for this
   (`sql::set_permissions`), and tell the owners before the update.
5. **Do not run 0.6.0 again after the first token with limited permissions exists.** The old
   program does not know the column: with it, a token that may only read can do everything, and
   nothing says so. In a gradual deployment, create no limited token before the old version has
   no more traffic. If you must go back to 0.6.0, first revoke each token that may not do
   everything (`sql::revoke`).

## 0.6.0 — 2026-12-23

No change; the version follows the workspace.

## 0.5.0 — 2026-12-23

No change; the version follows the workspace.

## 0.4.0 — 2026-12-23

No change; the version follows the workspace.

## 0.3.1 — 2026-12-22

No change; the version follows the workspace.

## 0.3.0 — 2026-12-22

### Changed (breaking)

- **The replace is guarded.** `CreateMode::Replace` is now
  `CreateMode::Replace { newest_seen: Option<i64> }`: the id of the newest active
  token that the owner saw, or `None` when the page showed no active token. The batch
  is `[INSERT_REPLACING_TOKEN, REVOKE_REPLACED_TOKENS]`: the insert happens only while
  the newest active token is still `newest_seen`, and the revoke changes only tokens
  older than the new one, only when the insert happened. Else nothing is stored and
  nothing is revoked. Before, of two replaces at the same time both returned a token
  and one of the two was revoked at once.
- **`sql::create` returns a `Create`** (was `Vec<Statement>`): `statements()` for the
  batch, and the reader `stored_id(&ids)`, which takes the `id` values of each result
  and reads result 0 for both modes; a list with another number of results (for
  example only the last result, as a host of 0.2.0 read the replace) is
  `Error::InvalidInput`, not "no row". The id is in result 0 for both modes (it was
  the last for the replace).
- **After an unknown outcome:** `Create::find_new()` (`FIND_NEW_TOKEN`) and
  `Create::found_new_id` find the new token by the digest of the host's own token:
  "stored and active" or "not stored". A second run of the same batch gives no row and
  no error, so its "no row" means "maybe stored". The README of 0.2.0 said that the
  unique digest makes such a retry fail; that was false.
- New constants `INSERT_REPLACING_TOKEN` and `REVOKE_REPLACED_TOKENS`.
  `REVOKE_PRINCIPAL_TOKENS` is unchanged; it is no longer part of the replace.
  No schema change.

### Upgrade from 0.2.0

1. Where the host builds `CreateMode::Replace`, pass `newest_seen`: the `id` of the
   first row of `sql::list` with `revoked_at` `NULL`, as the page showed it (for
   example a hidden form field), or `None` when it showed no active token.
2. `let create = sql::create(..)?;` run `create.statements()` as one batch, and read
   the results with `create.stored_id(&ids)?` (the `id` values of each result, in
   order); do not read a result yourself.
3. `None` from a batch whose outcome is known: the keys changed since the page was
   shown, nothing was stored or revoked. Show no token, and show the list again ("Your
   keys changed. Check them and try again.").
4. After an unknown outcome do not retry the batch: run `create.find_new()` and read it
   with `create.found_new_id(&ids)?`. `Some`: show the token once. `None`: show no
   token, and the list with "Your keys may have changed".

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
