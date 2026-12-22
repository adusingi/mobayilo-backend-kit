---
type: Part
title: "module subscription-payments::fact"
description: "Subscription facts: parsing and validation under the Dahlia schema."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `subscription-payments`](../subscription-payments.md) › module `subscription-payments::fact`

# module `subscription-payments::fact`

- Kind: module
- Code: [`crates/subscription-payments/src/fact.rs`](../../../../crates/subscription-payments/src/fact.rs)

## What it does

> Subscription facts: parsing and validation under the Dahlia schema.

## Entry points and pages

None.

## Uses

- [module `subscription-payments::fields`](fields.md) · approximate · `use` line · [`crates/subscription-payments/src/fact.rs:4`](../../../../crates/subscription-payments/src/fact.rs#L4)

Indirect: 1 more part, through the parts above.

## Used by

- [module `subscription-payments::lookup`](lookup.md) · approximate · `use` line · [`crates/subscription-payments/src/lookup.rs:4`](../../../../crates/subscription-payments/src/lookup.rs#L4)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__subscription_payments__fact["module fact"]:::this
  crate__subscription_payments__fields["module fields"]
  crate__subscription_payments__lookup["module lookup"]
  crate__subscription_payments__fact -.-> crate__subscription_payments__fields
  crate__subscription_payments__lookup -.-> crate__subscription_payments__fact
  classDef this stroke-width:3px
```
