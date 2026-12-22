---
type: Part
title: "module topup-payments::sql::plan"
description: "Statement builders: one batch per verified event or lookup."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `topup-payments`](../../topup-payments.md) › [module `topup-payments::sql`](../sql.md) › module `topup-payments::sql::plan`

# module `topup-payments::sql::plan`

- Kind: module
- Code: [`crates/topup-payments/src/sql/plan.rs`](../../../../../crates/topup-payments/src/sql/plan.rs)

## What it does

> Statement builders: one batch per verified event or lookup.

## Entry points and pages

None.

## Uses

- [crate `stripe-protocol`](../../stripe-protocol.md) · approximate · `use` line, path in the code, and 1 relation of a part inside · [`crates/topup-payments/src/sql/plan.rs:12`](../../../../../crates/topup-payments/src/sql/plan.rs#L12)
- [module `topup-payments::purchase`](../purchase.md) · approximate · `use` line · [`crates/topup-payments/src/sql/plan.rs:8`](../../../../../crates/topup-payments/src/sql/plan.rs#L8)
- [module `topup-payments::sql::statements`](statements.md) · approximate · `use` line · [`crates/topup-payments/src/sql/plan.rs:4`](../../../../../crates/topup-payments/src/sql/plan.rs#L4)

## Used by

- [module `topup-payments::sql::prune`](prune.md) · approximate · `use` line · [`crates/topup-payments/src/sql/prune.rs:10`](../../../../../crates/topup-payments/src/sql/prune.rs#L10)
- [module `topup-payments::sql::review`](review.md) · approximate · `use` line · [`crates/topup-payments/src/sql/review.rs:5`](../../../../../crates/topup-payments/src/sql/review.rs#L5)

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol("crate stripe-protocol · library"):::outside
  crate__topup_payments__purchase["module purchase"]:::outside
  crate__topup_payments__sql__plan["module plan"]:::this
  crate__topup_payments__sql__prune["module prune"]
  crate__topup_payments__sql__review["module review"]
  crate__topup_payments__sql__statements["module statements"]
  crate__topup_payments__sql__plan -.-> crate__stripe_protocol
  crate__topup_payments__sql__plan -.-> crate__topup_payments__purchase
  crate__topup_payments__sql__plan -.-> crate__topup_payments__sql__statements
  crate__topup_payments__sql__prune -.-> crate__topup_payments__sql__plan
  crate__topup_payments__sql__review -.-> crate__topup_payments__sql__plan
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
