---
type: Part
title: "module topup-payments::purchase"
description: "The durable purchase row and the safe next Checkout action."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `topup-payments`](../topup-payments.md) › module `topup-payments::purchase`

# module `topup-payments::purchase`

- Kind: module
- Code: [`crates/topup-payments/src/purchase.rs`](../../../../crates/topup-payments/src/purchase.rs)

## What it does

> The durable purchase row and the safe next Checkout action.

## Entry points and pages

None.

## Uses

- [crate `stripe-protocol`](../stripe-protocol.md) · approximate · `use` line, path in the code · [`crates/topup-payments/src/purchase.rs:6`](../../../../crates/topup-payments/src/purchase.rs#L6)

## Used by

- [module `topup-payments::sql`](sql.md) · approximate · 3 relations of parts inside · [`crates/topup-payments/src/sql/plan.rs:8`](../../../../crates/topup-payments/src/sql/plan.rs#L8)

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol("crate stripe-protocol · library"):::outside
  crate__topup_payments__purchase["module purchase"]:::this
  crate__topup_payments__sql["module sql"]
  crate__topup_payments__purchase -.-> crate__stripe_protocol
  crate__topup_payments__sql -.-> crate__topup_payments__purchase
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
