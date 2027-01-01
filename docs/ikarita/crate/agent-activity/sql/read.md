---
type: Part
title: "module agent-activity::sql::read"
description: "The pages that the owner reads."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-activity`](../../agent-activity.md) › [module `agent-activity::sql`](../sql.md) › module `agent-activity::sql::read`

# module `agent-activity::sql::read`

- Kind: module
- Code: [`crates/agent-activity/src/sql/read.rs`](../../../../../crates/agent-activity/src/sql/read.rs)

## What it does

> The pages that the owner reads.

## Entry points and pages

None.

## Uses

- [module `agent-activity::check`](../check.md) · approximate · `use` line, path in the code · [`crates/agent-activity/src/sql/read.rs:4`](../../../../../crates/agent-activity/src/sql/read.rs#L4)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__agent_activity__check["module check"]:::outside
  crate__agent_activity__sql__read["module read"]:::this
  crate__agent_activity__sql__read -.-> crate__agent_activity__check
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
