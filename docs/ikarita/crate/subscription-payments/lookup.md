---
type: Part
title: "module subscription-payments::lookup"
description: "The fresh subscription state: built only from Stripe's answer to a request that the host sent itself."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `subscription-payments`](../subscription-payments.md) › module `subscription-payments::lookup`

# module `subscription-payments::lookup`

- Kind: module
- Code: [`crates/subscription-payments/src/lookup.rs`](../../../../crates/subscription-payments/src/lookup.rs)

## What it does

> The fresh subscription state: built only from Stripe's answer to a
> request that the host sent itself.

## Entry points and pages

None.

## Uses

- [crate `stripe-protocol`](../stripe-protocol.md) · approximate · `use` line, path in the code · [`crates/subscription-payments/src/lookup.rs:8`](../../../../crates/subscription-payments/src/lookup.rs#L8)
- [module `subscription-payments::event`](event.md) · approximate · path in the code · [`crates/subscription-payments/src/lookup.rs:85`](../../../../crates/subscription-payments/src/lookup.rs#L85)
- [module `subscription-payments::fact`](fact.md) · approximate · `use` line · [`crates/subscription-payments/src/lookup.rs:4`](../../../../crates/subscription-payments/src/lookup.rs#L4)
- [module `subscription-payments::fields`](fields.md) · approximate · `use` line · [`crates/subscription-payments/src/lookup.rs:5`](../../../../crates/subscription-payments/src/lookup.rs#L5)

## Used by

- [module `subscription-payments::refresh`](refresh.md) · approximate · `use` line · [`crates/subscription-payments/src/refresh.rs:16`](../../../../crates/subscription-payments/src/refresh.rs#L16)

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol("crate stripe-protocol · library"):::outside
  crate__subscription_payments__event["module event"]
  crate__subscription_payments__fact["module fact"]
  crate__subscription_payments__fields["module fields"]
  crate__subscription_payments__lookup["module lookup"]:::this
  crate__subscription_payments__refresh["module refresh"]
  crate__subscription_payments__lookup -.-> crate__stripe_protocol
  crate__subscription_payments__lookup -.-> crate__subscription_payments__event
  crate__subscription_payments__lookup -.-> crate__subscription_payments__fact
  crate__subscription_payments__lookup -.-> crate__subscription_payments__fields
  crate__subscription_payments__refresh -.-> crate__subscription_payments__lookup
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
