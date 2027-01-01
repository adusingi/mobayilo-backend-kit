---
type: Part
title: "module agent-activity::sql::write"
description: "The insert of a record, and the prune of old ones."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-activity`](../../agent-activity.md) › [module `agent-activity::sql`](../sql.md) › module `agent-activity::sql::write`

# module `agent-activity::sql::write`

- Kind: module
- Code: [`crates/agent-activity/src/sql/write.rs`](../../../../../crates/agent-activity/src/sql/write.rs)

## What it does

> The insert of a record, and the prune of old ones.

## Entry points and pages

None.

## Uses

- [module `agent-activity::check`](../check.md) · approximate · `use` line, path in the code · [`crates/agent-activity/src/sql/write.rs:4`](../../../../../crates/agent-activity/src/sql/write.rs#L4)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__agent_activity__check["module check"]:::outside
  crate__agent_activity__sql__write["module write"]:::this
  crate__agent_activity__sql__write -.-> crate__agent_activity__check
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
