---
type: Part
title: "module agent-activity::sql"
description: "The storage contract for Cloudflare D1 and SQLite."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-activity`](../agent-activity.md) › module `agent-activity::sql`

# module `agent-activity::sql`

- Kind: module
- Code: [`crates/agent-activity/src/sql/mod.rs`](../../../../crates/agent-activity/src/sql/mod.rs)

## What it does

> The storage contract for Cloudflare D1 and SQLite.
>
> The crate does no I/O. This module gives the schema ([`SCHEMA`]) and each
> statement as a documented constant, and functions that pair a statement
> with its parameters in the right order. Each statement is one atomic unit.
>
> 1. **Insert** ([`insert`]) adds one record. It is a normal statement, so it
>    can also be a part of the batch that makes the change.
> 2. **List** ([`list`], [`list_for_token`]) reads one page of one principal,
>    newest first. The cursor is the id of the last row of the page before,
>    so a new record never moves a page. A page reads only its own rows.
> 3. **Prune** ([`prune`], [`prune_principal`]) removes old records, at most
>    [`MAX_ROWS`] in one run.
>
> Nothing changes a record after its insert.
>
> Parameters are numbered (`?1`, `?2`, ...); each statement uses every
> number from 1 to its parameter count. Integers are all below 2^53, so a
> JavaScript number holds them exactly.

## Entry points and pages

None.

## Uses

- [module `agent-activity::check`](check.md) · approximate · path in the code, and 2 relations of parts inside · [`crates/agent-activity/src/sql/mod.rs:74`](../../../../crates/agent-activity/src/sql/mod.rs#L74)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__agent_activity__check["module check"]
  crate__agent_activity__sql["module sql"]:::this
  crate__agent_activity__sql -.-> crate__agent_activity__check
  classDef this stroke-width:3px
```

## Inside

This part has 3 parts inside, 1 related part outside and 2 relations.

```mermaid
flowchart TB
  crate__agent_activity__check["module check"]:::outside
  subgraph crate__agent_activity__sql ["module sql"]
    crate__agent_activity__sql__read["module read"]
    crate__agent_activity__sql__schema["module schema"]
    crate__agent_activity__sql__write["module write"]
  end
  crate__agent_activity__sql__read -.-> crate__agent_activity__check
  crate__agent_activity__sql__write -.-> crate__agent_activity__check
  classDef outside stroke-dasharray:4 3
```

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `agent-activity::sql::read`](sql/read.md) · The pages that the owner reads. · uses 1, used by 0
- [module `agent-activity::sql::schema`](sql/schema.md) · The schema of the storage contract. · uses 0, used by 0
- [module `agent-activity::sql::write`](sql/write.md) · The insert of a record, and the prune of old ones. · uses 1, used by 0
