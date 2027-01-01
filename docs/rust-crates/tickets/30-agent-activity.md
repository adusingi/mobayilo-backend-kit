---
type: Ticket
title: "30 — agent-activity: who did what, and when"
description: A logic crate that keeps a record of the actions of agents in D1 or SQLite, for a page that the owner can read.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["29"]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T17:31:47+09:00" }
---

# 30 — agent-activity: who did what, and when

Part of [the map](../map.md).

## Why

When an agent acts for a person, the person must be able to see what it did. No product keeps this today.

## Scope of the first version

- A record: time, token id and its name at that time, tool, interface, outcome, an optional short target
  (an id or a link) and an optional group of effects (read, change, publish). **No argument and no text of
  the caller**, except the bounded target that the product gives.
- From a `Report` of `agent-surface` to a record, without a dependency of `agent-surface` on this crate.
- SQL in the style of `api-tokens`: `SCHEMA`, insert, list newest first with a cursor, list for one token,
  prune by age. Reads of stored data can be left out (a choice of the product).
- Pure: no I/O. It builds for wasm32.

## Not in this ticket

The notice to the owner (email, daily summary, grouping). The record must hold what a later notice needs.

## Done when

- [x] A test for each statement on real SQLite, and a query plan that reads only the rows of a page
- [x] The crate is in the wasm32 list of the CI
- [x] Every gate of the map passes (fmt, clippy with all features, tests, audit, deny, files under 300 lines, docs on every public item)
- [x] README with a short "use it" example that a test compiles, "What the host must do itself" and "Risks you accept"; CHANGELOG; the crate is in the root README and in `crates/PROVENANCE.md`
- [x] `## Outcome` written: what was built, what was measured, what stays open

## Outcome

Written by the worker on 2027-01-01, on the branch `feat/30-agent-activity`. No other agent has
reviewed the change yet; that is ticket 31.

### What is there

- `crates/agent-activity`, with no dependency: `Action`, `Effect` (read, change, publish), and in
  `sql` the `SCHEMA`, `insert`, `list`, `list_for_token`, `prune` and `prune_principal`.
- The feature `agent-activity` of `worker-host`. One batch can now hold statements of more than one
  type, so a change and its record fit in one D1 batch.
- `examples/agent-worker` keeps a record of each change and each publish, and has the new tool
  `publish_note`. The code of the README is in it, and a test compares both.
- `ActiveToken::name()` in `api-tokens`.

### What was measured

- Each statement on real SQLite, in the tests of the crate. The query plan of each one names its index,
  without statistics, and with 200 000 rows and `ANALYZE`, for two different shares of the principals.
- On the local D1: a page of 20 rows reads 20 rows, in a table with 5 000 more records. This is the
  number that D1 gives. It is the same with a cursor and for one token.
- On the local Workers runtime, 102 checks. Over REST, MCP and A2A a saved note makes one record with the
  name of its token. A call without a token, with an unknown, a revoked or a malformed one makes none.
- 46 guards were turned off one at a time: 44 in the crate and 2 in the README example. In the first run
  three had no test that failed, and one made a test run without end. The tests are corrected, and now a
  test fails for each of the 46.
- All gates passed on a local computer. Nothing was run on a deployed Worker or on a real D1.

### A wrong value: refused or cut

Who and when (app, principal, token id, time) is refused, because a changed one would be a record about
another person. All other text is cut with `…` and cleaned, so that it never loses a record.
The values of an `ActiveToken` always pass the first rule, so only a mistake in the program can break it.

### Decisions that the design did not have, or that differ

- **`api-tokens` had to change.** An `ActiveToken` did not know its name. `FoundRow` has the new field
  `name`, in the same unreleased version that already changes it.
- **`prune` is by app, not by principal.** A cron trigger has no principal, and the records of a
  person who never comes back must go too. `prune_principal` is the one by app and principal, and it
  also serves an account that closes.
- **The SQLite tests are in the crate** (`tests/sqlite`), not in one more example. `sqlx` is only a
  dependency of the tests.
- **A call over the rate limit makes no record,** also with an active token: `caller` gives no token then.
- **A mark that turns the direction of text is replaced too,** not only a control character, because it can
  make the page of the owner say something else.

### A later notice, from the stored data

No change of the schema is needed. The notice keeps its own "last id that I have sent"; an id is never
used again.

- **At once for publish:** the host has the record in its hand when it writes it. To put the calls of one
  token in ten minutes together, it reads `list_for_token` and stops at the first row that is older.
  The index `agent_activity_token` serves it.
- **One summary each day for changes:** the query `DAILY_SUMMARY` in `tests/sqlite/plans.rs`, by app and
  time, with one group for each principal, token and tool. The index `agent_activity_time` serves it. It
  reads every record of the app of that day, also publishes, and it needs `INDEXED BY`: after `ANALYZE`,
  SQLite chose another index and read every record of the app.

### What stays open

- With the default order, a Worker that stops between the action and the record leaves no record and no log
  line. The batch is the answer for a product that cannot accept this.
- In a batch, a change that finds no row still stores its record with `ok`. The README says how to avoid it.
- A refused call has no target, because `agent-surface` does not run the tool.
- The time on a deployed Worker, and the page of the crate on the site, come with the release of 0.7.0.
