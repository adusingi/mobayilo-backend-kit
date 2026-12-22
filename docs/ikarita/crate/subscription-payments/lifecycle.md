---
type: Part
title: "module subscription-payments::lifecycle"
description: "Step 3 of a subscription webhook: a pure decision that compares the verified event and the fresh subscription with the host's own row."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `subscription-payments`](../subscription-payments.md) › module `subscription-payments::lifecycle`

# module `subscription-payments::lifecycle`

- Kind: module
- Code: [`crates/subscription-payments/src/lifecycle.rs`](../../../../crates/subscription-payments/src/lifecycle.rs)

## What it does

> Step 3 of a subscription webhook: a pure decision that compares the
> verified event and the fresh subscription with the host's own row.

## Entry points and pages

None.

## Uses

- [module `subscription-payments::fields`](fields.md) · approximate · `use` line · [`crates/subscription-payments/src/lifecycle.rs:4`](../../../../crates/subscription-payments/src/lifecycle.rs#L4)
- [module `subscription-payments::sql`](sql.md) · approximate · `use` line · [`crates/subscription-payments/src/lifecycle.rs:5`](../../../../crates/subscription-payments/src/lifecycle.rs#L5)

Indirect: 2 more parts, through the parts above.

## Used by

- [module `subscription-payments::refresh`](refresh.md) · approximate · `use` line, path in the code · [`crates/subscription-payments/src/refresh.rs:15`](../../../../crates/subscription-payments/src/refresh.rs#L15)

## Neighbours

```mermaid
flowchart TB
  crate__subscription_payments__fields["module fields"]
  crate__subscription_payments__lifecycle["module lifecycle"]:::this
  crate__subscription_payments__refresh["module refresh"]
  crate__subscription_payments__sql["module sql"]
  crate__subscription_payments__lifecycle -.-> crate__subscription_payments__fields
  crate__subscription_payments__lifecycle -.-> crate__subscription_payments__sql
  crate__subscription_payments__refresh -.-> crate__subscription_payments__lifecycle
  classDef this stroke-width:3px
```
