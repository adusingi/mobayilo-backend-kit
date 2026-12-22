---
type: Part
title: "module subscription-payments::refresh"
description: "A refresh without an event: when `crate::access` answered `RefreshFirst`, or a batch left the row unsettled (finding P-L2)."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `subscription-payments`](../subscription-payments.md) › module `subscription-payments::refresh`

# module `subscription-payments::refresh`

- Kind: module
- Code: [`crates/subscription-payments/src/refresh.rs`](../../../../crates/subscription-payments/src/refresh.rs)

## What it does

> A refresh without an event: when [`crate::access`] answered
> `RefreshFirst`, or a batch left the row unsettled (finding P-L2).
>
> Every refresh ends in a batch that says what the row is after it. When
> Stripe's answer can be stored, the batch writes it. When it cannot (a
> price the host does not sell, a contradiction with the customer row, a
> shape this crate does not read), no further refresh can help until
> something changes: the batch marks the row `held`, and [`crate::access`]
> stops asking for refreshes of a held row. So a refresh that reads
> Stripe's subscription costs at most one Stripe call per write of the
> row. A refresh that fails (`Err`: the transport, or an error answer of
> Stripe) writes nothing, and the row asks again at the next access
> check: throttle failed refreshes in the host (finding F7b).

## Entry points and pages

None.

## Uses

- [crate `stripe-protocol`](../stripe-protocol.md) · approximate · `use` line · [`crates/subscription-payments/src/refresh.rs:19`](../../../../crates/subscription-payments/src/refresh.rs#L19)
- [module `subscription-payments::lifecycle`](lifecycle.md) · approximate · `use` line, path in the code · [`crates/subscription-payments/src/refresh.rs:15`](../../../../crates/subscription-payments/src/refresh.rs#L15)
- [module `subscription-payments::lookup`](lookup.md) · approximate · `use` line · [`crates/subscription-payments/src/refresh.rs:16`](../../../../crates/subscription-payments/src/refresh.rs#L16)
- [module `subscription-payments::sql`](sql.md) · approximate · `use` line · [`crates/subscription-payments/src/refresh.rs:17`](../../../../crates/subscription-payments/src/refresh.rs#L17)

Indirect: 4 more parts, through the parts above.

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol("crate stripe-protocol · library"):::outside
  crate__subscription_payments__lifecycle["module lifecycle"]
  crate__subscription_payments__lookup["module lookup"]
  crate__subscription_payments__refresh["module refresh"]:::this
  crate__subscription_payments__sql["module sql"]
  crate__subscription_payments__refresh -.-> crate__stripe_protocol
  crate__subscription_payments__refresh -.-> crate__subscription_payments__lifecycle
  crate__subscription_payments__refresh -.-> crate__subscription_payments__lookup
  crate__subscription_payments__refresh -.-> crate__subscription_payments__sql
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
