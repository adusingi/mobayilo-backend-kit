---
type: Part
title: "module topup-payments::sql::review"
description: "Operator statements: list the purchases whose credit is held, release a hold after an operator checked the charge in Stripe (R-L2), and close a dispute that no readable event closed (P-L3)."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `topup-payments`](../../topup-payments.md) › [module `topup-payments::sql`](../sql.md) › module `topup-payments::sql::review`

# module `topup-payments::sql::review`

- Kind: module
- Code: [`crates/topup-payments/src/sql/review.rs`](../../../../../crates/topup-payments/src/sql/review.rs)

## What it does

> Operator statements: list the purchases whose credit is held, release
> a hold after an operator checked the charge in Stripe (R-L2), and close
> a dispute that no readable event closed (P-L3).

## Entry points and pages

None.

## Uses

- [crate `stripe-protocol`](../../stripe-protocol.md) · approximate · `use` line, path in the code, and 1 relation of a part inside · [`crates/topup-payments/src/sql/review.rs:9`](../../../../../crates/topup-payments/src/sql/review.rs#L9)
- [module `topup-payments::purchase`](../purchase.md) · approximate · `use` line · [`crates/topup-payments/src/sql/review.rs:7`](../../../../../crates/topup-payments/src/sql/review.rs#L7)
- [module `topup-payments::sql::plan`](plan.md) · approximate · `use` line · [`crates/topup-payments/src/sql/review.rs:5`](../../../../../crates/topup-payments/src/sql/review.rs#L5)

Indirect: 1 more part, through the parts above.

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol("crate stripe-protocol · library"):::outside
  crate__topup_payments__purchase["module purchase"]:::outside
  crate__topup_payments__sql__plan["module plan"]
  crate__topup_payments__sql__review["module review"]:::this
  crate__topup_payments__sql__review -.-> crate__stripe_protocol
  crate__topup_payments__sql__review -.-> crate__topup_payments__purchase
  crate__topup_payments__sql__review -.-> crate__topup_payments__sql__plan
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
