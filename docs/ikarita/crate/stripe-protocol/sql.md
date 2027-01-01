---
type: Part
title: "module stripe-protocol::sql"
description: "The statement type of the SQL contracts in `topup-payments` and `subscription-payments`."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `stripe-protocol`](../stripe-protocol.md) › module `stripe-protocol::sql`

# module `stripe-protocol::sql`

- Kind: module
- Code: [`crates/stripe-protocol/src/sql.rs`](../../../../crates/stripe-protocol/src/sql.rs)

## What it does

> The statement type of the SQL contracts in `topup-payments` and
> `subscription-payments`.
>
> The crates do no I/O. They return each statement as a constant SQL text
> with numbered parameters (`?1`, `?2`, ...) and the values in that order.
> A host runs them with its own driver: `D1Database::prepare(..).bind(..)`
> and `batch` on a Cloudflare Worker, or one transaction on SQLite. The
> texts are written for SQLite (the dialect of D1). D1 and SQLite are
> supported; PostgreSQL is not supported in this release.
>
> **Integers on D1.** A Worker binds numbers as JavaScript doubles, which
> are exact only up to [`MAX_SAFE_INTEGER`]. Every integer that the
> contracts bind is far below it (times up to the year 9999, amounts and
> units up to `i32::MAX`, flags). An adapter checks it anyway with
> [`Statement::safe_for_d1`] and refuses a statement that is not.

## Entry points and pages

None.

## Uses

None.

## Used by

- [crate `subscription-payments`](../subscription-payments.md) · approximate · 2 relations of parts inside · [`crates/subscription-payments/src/binding.rs:16`](../../../../crates/subscription-payments/src/binding.rs#L16)
- [crate `topup-payments`](../topup-payments.md) · approximate · 4 relations of parts inside · [`crates/topup-payments/src/sql/mod.rs:57`](../../../../crates/topup-payments/src/sql/mod.rs#L57)
- [crate `worker-host`](../worker-host.md) · approximate · 1 relation of a part inside · [`crates/worker-host/src/d1/statement.rs:117`](../../../../crates/worker-host/src/d1/statement.rs#L117)

## Neighbours

```mermaid
flowchart TB
  crate__subscription_payments("crate subscription-payments · library"):::outside
  crate__topup_payments("crate topup-payments · library"):::outside
  crate__worker_host("crate worker-host · library"):::outside
  crate__stripe_protocol__sql["module sql"]:::this
  crate__subscription_payments -.-> crate__stripe_protocol__sql
  crate__topup_payments -.-> crate__stripe_protocol__sql
  crate__worker_host -.-> crate__stripe_protocol__sql
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
