---
type: Part
title: "module agent-activity::check"
description: "The two rules for a value: who and when is refused, other text is kept."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-activity`](../agent-activity.md) › module `agent-activity::check`

# module `agent-activity::check`

- Kind: module
- Code: [`crates/agent-activity/src/check.rs`](../../../../crates/agent-activity/src/check.rs)

## What it does

> The two rules for a value: who and when is refused, other text is kept.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `agent-activity::sql`](sql.md) · approximate · path in the code, and 2 relations of parts inside · [`crates/agent-activity/src/sql/mod.rs:74`](../../../../crates/agent-activity/src/sql/mod.rs#L74)

## Neighbours

```mermaid
flowchart TB
  crate__agent_activity__check["module check"]:::this
  crate__agent_activity__sql["module sql"]
  crate__agent_activity__sql -.-> crate__agent_activity__check
  classDef this stroke-width:3px
```
