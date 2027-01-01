---
type: Ticket
title: "29 — api-tokens: permissions on a token"
description: A token can hold a list of permission names of the product, checked before a tool runs, with a migration that gives old tokens no permission.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["25"]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T16:20:00+09:00" }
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

- [ ] A test for each guard on real SQLite, also for a database that was made by 0.6.0 and then migrated
- [ ] A token without a permission runs no tool of the README example, over REST, MCP and A2A
- [ ] Every gate of the map passes (fmt, clippy with all features, tests, audit, deny, files under 300 lines, docs on every public item)
- [ ] README with a short "use it" example that a test compiles, "What the host must do itself" and "Risks you accept"; CHANGELOG; the crate is in the root README and in `crates/PROVENANCE.md`
- [ ] `## Outcome` written: what was built, what was measured, what stays open
