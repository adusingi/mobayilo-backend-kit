---
type: Part
title: "module subscription-payments::sql"
description: "The storage contract for Cloudflare D1 and SQLite."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `subscription-payments`](../subscription-payments.md) › module `subscription-payments::sql`

# module `subscription-payments::sql`

- Kind: module
- Code: [`crates/subscription-payments/src/sql/mod.rs`](../../../../crates/subscription-payments/src/sql/mod.rs)

## What it does

> The storage contract for Cloudflare D1 and SQLite.
>
> One row per subscription (not one "current" pointer per user), so a
> second paid subscription keeps its own row and its own access when the
> first ends (finding L6). Each row is written only from a fresh lookup,
> by one guarded upsert ([`UPSERT_SUBSCRIPTION`]): a terminal status is
> final, fetches are ordered by the row's `revision` and by Stripe's facts
> (never by a host clock), and a row never changes its user or customer.
> Parameters are numbered (`?1`, `?2`, ...).
>
> The contract is for Cloudflare D1 and SQLite. PostgreSQL is not
> supported in this release.

## Entry points and pages

None.

## Uses

- [crate `stripe-protocol`](../stripe-protocol.md) · approximate · 1 relation of a part inside · [`crates/subscription-payments/src/sql/mod.rs:17`](../../../../crates/subscription-payments/src/sql/mod.rs#L17)
- [module `subscription-payments::binding`](binding.md) · approximate · `use` line, path in the code · [`crates/subscription-payments/src/sql/mod.rs:14`](../../../../crates/subscription-payments/src/sql/mod.rs#L14)
- [module `subscription-payments::fields`](fields.md) · approximate · `use` line · [`crates/subscription-payments/src/sql/mod.rs:15`](../../../../crates/subscription-payments/src/sql/mod.rs#L15)

## Used by

- [module `subscription-payments::binding`](binding.md) · approximate · `use` line, path in the code · [`crates/subscription-payments/src/binding.rs:13`](../../../../crates/subscription-payments/src/binding.rs#L13)
- [module `subscription-payments::lifecycle`](lifecycle.md) · approximate · `use` line · [`crates/subscription-payments/src/lifecycle.rs:5`](../../../../crates/subscription-payments/src/lifecycle.rs#L5)
- [module `subscription-payments::refresh`](refresh.md) · approximate · `use` line · [`crates/subscription-payments/src/refresh.rs:17`](../../../../crates/subscription-payments/src/refresh.rs#L17)

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol("crate stripe-protocol · library"):::outside
  crate__subscription_payments__binding["module binding"]
  crate__subscription_payments__fields["module fields"]
  crate__subscription_payments__lifecycle["module lifecycle"]
  crate__subscription_payments__refresh["module refresh"]
  crate__subscription_payments__sql["module sql"]:::this
  crate__subscription_payments__binding -.-> crate__subscription_payments__sql
  crate__subscription_payments__lifecycle -.-> crate__subscription_payments__sql
  crate__subscription_payments__refresh -.-> crate__subscription_payments__sql
  crate__subscription_payments__sql -.-> crate__stripe_protocol
  crate__subscription_payments__sql -.-> crate__subscription_payments__binding
  crate__subscription_payments__sql -.-> crate__subscription_payments__fields
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```

## Inside

This part has 2 parts inside, 0 related parts outside and 0 relations.

```mermaid
flowchart TB
  subgraph crate__subscription_payments__sql ["module sql"]
    crate__subscription_payments__sql__hold["module hold"]
    crate__subscription_payments__sql__upsert["module upsert"]
  end
```

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `subscription-payments::sql::hold`](sql/hold.md) · The settlement of a row after a batch, and the hold of a row that a refresh cannot settle (finding P-L2). · uses 0, used by 0
- [module `subscription-payments::sql::upsert`](sql/upsert.md) · The one write of a fetched subscription state, and its ordering rule. · uses 0, used by 0
