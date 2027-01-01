---
type: Ticket
title: "30 — agent-activity: who did what, and when"
description: A logic crate that keeps a record of the actions of agents in D1 or SQLite, for a page that the owner can read.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["29"]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T16:20:00+09:00" }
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

- [ ] A test for each statement on real SQLite, and a query plan that reads only the rows of a page
- [ ] The crate is in the wasm32 list of the CI
- [ ] Every gate of the map passes (fmt, clippy with all features, tests, audit, deny, files under 300 lines, docs on every public item)
- [ ] README with a short "use it" example that a test compiles, "What the host must do itself" and "Risks you accept"; CHANGELOG; the crate is in the root README and in `crates/PROVENANCE.md`
- [ ] `## Outcome` written: what was built, what was measured, what stays open
