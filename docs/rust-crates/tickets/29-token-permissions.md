---
type: Ticket
title: "29 — api-tokens: permissions on a token"
description: A token can hold a list of permission names of the product, checked before a tool runs, with a migration that gives old tokens no permission.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["25"]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T16:26:56+09:00" }
---

# 29 — api-tokens: permissions on a token

Part of [the map](../map.md).

## Why

An active token can do everything today. An agent that only reads needs a token that can only read, and
"publish" must be a separate yes. A question in the program is no protection, because an agent can answer
it alone; the permission of the token is.

## Decisions (taken by the CTO session, the owner can change them before the release)

- **The product chooses the names**, for example `read`, `write`, `publish` or `site:blog`. The crate
  knows no name.
- **An old token has no permission** after the migration, until the owner gives it one. Nothing gets a
  right by accident. The README says what a product with live tokens must do.

## Scope

- `Permissions`: a checked set of names (`a`–`z`, `0`–`9`, `-`, `_`, `:`, bounded in length and number),
  sorted, stored as one text with single spaces. An unknown or malformed stored text gives no permission.
- New column `permissions TEXT NOT NULL DEFAULT ''` in `SCHEMA`, and `MIGRATION_0_7` for a database of
  0.6.0.
- `create` takes the permissions, `list` and `find_active` give them, `ActiveToken::allows(name)`.
- Changing the permissions of a token: by id **and** principal, in one guarded statement.
- The README shows the step between `Registry::target` and `Admission::Forbidden` in `agent-surface`, as
  tested code.

## Done when

- [x] A test for each guard on real SQLite, also for a database that was made by 0.6.0 and then migrated
- [x] A token without a permission runs no tool of the README example, over REST, MCP and A2A
- [x] Every gate of the map passes (fmt, clippy with all features, tests, audit, deny, files under 300 lines, docs on every public item)
- [x] README with a short "use it" example that a test compiles, "What the host must do itself" and "Risks you accept"; CHANGELOG; the crate is in the root README and in `crates/PROVENANCE.md`
- [x] `## Outcome` written: what was built, what was measured, what stays open

## Outcome

Written by the worker on 2027-01-01, on the branch `feat/29-token-permissions`. No other agent has
reviewed the change yet; that is ticket 31.

### What is there

- `Permissions` in `crates/api-tokens`: at most 32 names of 1 to 64 bytes, sorted, stored as one text.
  `Permissions::from_stored` accepts only the exact text that the crate writes; all other text gives
  no permission.
- `sql::create` takes the permissions. `FoundRow`, `FIND_ACTIVE_TOKEN` and `LIST_TOKENS` have the
  column. `ActiveToken::allows(name)` answers for one name.
- `sql::set_permissions` changes the whole set by id, app and principal, never on a revoked token. The
  number of changed rows tells the host if it happened.
- `sql::MIGRATION_0_7` for a database of 0.2.0 to 0.6.0 (the table is the same in all of them).
- The README of `api-tokens` has the check between `Registry::target` and `Admission::Forbidden`.
  `tests/readme_host` of `agent-surface` runs this code and compares it with the README.

### What was measured

- On real SQLite: each statement, and the migration of a database that the schema text of the tag
  `v0.6.0` made, with an unused, a used and a revoked token. A second run of the migration fails
  and every row stays the same.
- A token without the permission gets a 403 over REST, MCP and A2A, and the tool does not run. The
  header names the missing permission, and the answer has no token, hint or principal.
- 22 guards were turned off one at a time, five of them in the README example. A test failed for each.
  For the SQL, only tests that run on SQLite count, not the ones that compare the text of a statement.
- All gates passed on 2027-01-01 on a local computer, also the browser test of `examples/worker-starter`.
  Nothing was run on a deployed Worker or on a real D1.

### Decisions that the design did not have, or that differ

- **The missing permission is in the header `WWW-Authenticate`** (`insufficient_scope`, RFC 6750), not in
  the body. So `agent-surface` needs no change in its code.
- **The text must be exact, also in its order.** `write read` is damaged text, because the crate never
  writes it.
- **An imported token has no permission.** `sql::import` did not change; the host calls
  `set_permissions` after it.
- **"Expired" tokens were not tested, because the crate has no expiry.** The test has a token that was last
  used a year ago in its place.
- **The README says that only a signed-in person changes permissions.** Else a token that may only read
  could make a token that may write.
- `examples/worker-starter` does not use `api-tokens`, so nothing changed there.

### What stays open

- A client that shows only the text of an error does not show the name of the missing permission. A later
  change of `Admission::Forbidden` in `agent-surface` can add it to the body, but it is a breaking one.
- Two pages that are open at the same time: the last change of permissions wins (README, risk 9).
- The page of the crate on the site describes the release. It needs the permissions at the release of
  0.7.0, and the root README needs its "Upgrade" part then.
