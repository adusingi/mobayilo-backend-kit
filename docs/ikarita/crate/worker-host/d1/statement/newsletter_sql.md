---
type: Part
title: "module worker-host::d1::statement::newsletter_sql"
description: "No description yet."
x-ikarita-format: "1"
---

[Map](../../../../README.md) › [crate `worker-host`](../../../worker-host.md) › [module `worker-host::d1`](../../d1.md) › [module `worker-host::d1::statement`](../statement.md) › module `worker-host::d1::statement::newsletter_sql`

# module `worker-host::d1::statement::newsletter_sql`

- Kind: module
- Code: [`crates/worker-host/src/d1/statement.rs:90`](../../../../../../crates/worker-host/src/d1/statement.rs#L90)

## What it does

No description yet.

## Entry points and pages

None.

## Uses

- [crate `newsletter`](../../../newsletter.md) · approximate · 1 relation of a part inside · [`crates/worker-host/src/d1/statement.rs:92`](../../../../../../crates/worker-host/src/d1/statement.rs#L92)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__newsletter("crate newsletter · library"):::outside
  crate__worker_host__d1__statement__newsletter_Usql["module newsletter_sql"]:::this
  crate__worker_host__d1__statement__newsletter_Usql -.-> crate__newsletter
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
