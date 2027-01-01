---
type: Part
title: "module forms::sql"
description: "The storage contract for Cloudflare D1 and SQLite: one send per stamp and the daily limits."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `forms`](../forms.md) › module `forms::sql`

# module `forms::sql`

- Kind: module
- Code: [`crates/forms/src/sql/mod.rs`](../../../../crates/forms/src/sql/mod.rs)

## What it does

> The storage contract for Cloudflare D1 and SQLite: one send per stamp
> and the daily limits.
>
> The crate does no I/O. This module gives the schema ([`SCHEMA`]) and
> each statement as a documented constant, and functions that pair a
> statement with its parameters in the right order. A host runs them with
> its own driver: `D1Database::prepare(..).bind(..)` on a Worker, or SQLx
> on SQLite. The `forms-sqlite` example runs them on a real SQLite
> database, with requests at the same time.
>
> 1. **Record** ([`record`]) is ONE batch of two statements (a D1
>    `batch`, one transaction on SQLite). It runs after every other check
>    and before the send. [`RECORD_SEND`] stores the send only while the
>    stamp is new and no daily limit is reached; the three counts and the
>    insert are one atomic unit, so parallel requests cannot pass a limit
>    together. A known stamp runs none of the counts and writes nothing.
>    [`FIND_STAMP`] then says whether the stamp is stored, so a second send
>    of a stamp is told apart from a reached limit. [`Record::decide`]
>    reads the rows of both.
> 2. **Prune** ([`prune`], [`PRUNE_SENDS`]) deletes the rows older than 7
>    days: they no longer count, and no stamp can come back. Run it from a
>    cron trigger.
>
> Time: the host binds `now` in Unix **seconds**, below
> [`crate::LATEST_UNIX_SECONDS`] (on a Worker,
> `Math.floor(Date.now() / 1000)`); a builder refuses milliseconds.
> Integers are all below 2^53, so a JavaScript number holds them exactly.
> Parameters are numbered (`?1`, `?2`, ...); each statement uses every
> number from 1 to its parameter count.

## Entry points and pages

None.

## Uses

None.

## Used by

- [crate `worker-host`](../worker-host.md) · approximate · 1 relation of a part inside · [`crates/worker-host/src/d1/statement.rs:81`](../../../../crates/worker-host/src/d1/statement.rs#L81)

## Neighbours

```mermaid
flowchart TB
  crate__worker_host("crate worker-host · library"):::outside
  crate__forms__sql["module sql"]:::this
  crate__worker_host -.-> crate__forms__sql
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```

## Inside

This part has 2 parts inside, 0 related parts outside and 0 relations.

```mermaid
flowchart TB
  subgraph crate__forms__sql ["module sql"]
    crate__forms__sql__record["module record"]
    crate__forms__sql__schema["module schema"]
  end
```

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `forms::sql::record`](sql/record.md) · The record batch (one send per stamp and the daily limits), its decision, and the prune. · uses 0, used by 0
- [module `forms::sql::schema`](sql/schema.md) · The schema of the storage contract. · uses 0, used by 0
