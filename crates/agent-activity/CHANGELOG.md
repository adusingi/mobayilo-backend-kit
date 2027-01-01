---
type: Changelog
title: agent-activity changelog
description: Changes of the agent-activity crate, newest first.
tags: [rust, agents, activity, changelog]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T19:21:52+09:00" }
---

# Changelog

## 0.7.0 — 2027-01-01

Added (ticket 30): the crate.

- `Action`, one call of a tool by an active token, and `Effect`: read, change or publish.
- `sql::SCHEMA`, the table `agent_activity` with its three indexes.
- `sql::insert`: text that is too long or strange is cut or cleaned, and never loses the record.
- `sql::list` and `sql::list_for_token`: pages of one principal, newest first, with the id as
  the cursor.
- README: with the batch, `keep` still keeps the calls that were refused or failed (review 31).
- `sql::prune` and `sql::prune_principal`: remove old records, at most 1,000 in one run.
