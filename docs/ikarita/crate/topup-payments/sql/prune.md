---
type: Part
title: "module topup-payments::sql::prune"
description: "Prune statements for rows that exactly-once credit no longer needs (finding R-N4)."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `topup-payments`](../../topup-payments.md) › [module `topup-payments::sql`](../sql.md) › module `topup-payments::sql::prune`

# module `topup-payments::sql::prune`

- Kind: module
- Code: [`crates/topup-payments/src/sql/prune.rs`](../../../../../crates/topup-payments/src/sql/prune.rs)

## What it does

> Prune statements for rows that exactly-once credit no longer needs
> (finding R-N4). Run them from a cron trigger, as ONE batch.
>
> Money records are never pruned (finding P-M1): a refund, dispute or
> failed-refund row that no purchase holds yet can belong to an own
> payment that a late lookup binds, at any age. It cannot be told apart
> from a row of another application on the same Stripe account, so every
> such row is kept; the storage cost is small.

## Entry points and pages

None.

## Uses

- [crate `stripe-protocol`](../../stripe-protocol.md) · approximate · 1 relation of a part inside · [`crates/topup-payments/src/sql/prune.rs:13`](../../../../../crates/topup-payments/src/sql/prune.rs#L13)
- [module `topup-payments::purchase`](../purchase.md) · approximate · `use` line · [`crates/topup-payments/src/sql/prune.rs:12`](../../../../../crates/topup-payments/src/sql/prune.rs#L12)
- [module `topup-payments::sql::plan`](plan.md) · approximate · `use` line · [`crates/topup-payments/src/sql/prune.rs:10`](../../../../../crates/topup-payments/src/sql/prune.rs#L10)

Indirect: 1 more part, through the parts above.

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol("crate stripe-protocol · library"):::outside
  crate__topup_payments__purchase["module purchase"]:::outside
  crate__topup_payments__sql__plan["module plan"]
  crate__topup_payments__sql__prune["module prune"]:::this
  crate__topup_payments__sql__prune -.-> crate__stripe_protocol
  crate__topup_payments__sql__prune -.-> crate__topup_payments__purchase
  crate__topup_payments__sql__prune -.-> crate__topup_payments__sql__plan
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
