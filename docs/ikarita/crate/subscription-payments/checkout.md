---
type: Part
title: "module subscription-payments::checkout"
description: "Planning of the customer and Checkout steps, without granting access."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `subscription-payments`](../subscription-payments.md) › module `subscription-payments::checkout`

# module `subscription-payments::checkout`

- Kind: module
- Code: [`crates/subscription-payments/src/checkout.rs`](../../../../crates/subscription-payments/src/checkout.rs)

## What it does

> Planning of the customer and Checkout steps, without granting access.

## Entry points and pages

None.

## Uses

- [crate `stripe-protocol`](../stripe-protocol.md) · approximate · `use` line · [`crates/subscription-payments/src/checkout.rs:9`](../../../../crates/subscription-payments/src/checkout.rs#L9)
- [module `subscription-payments::fields`](fields.md) · approximate · `use` line · [`crates/subscription-payments/src/checkout.rs:3`](../../../../crates/subscription-payments/src/checkout.rs#L3)
- [module `subscription-payments::requests`](requests.md) · approximate · `use` line · [`crates/subscription-payments/src/checkout.rs:4`](../../../../crates/subscription-payments/src/checkout.rs#L4)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol("crate stripe-protocol · library"):::outside
  crate__subscription_payments__checkout["module checkout"]:::this
  crate__subscription_payments__fields["module fields"]
  crate__subscription_payments__requests["module requests"]
  crate__subscription_payments__checkout -.-> crate__stripe_protocol
  crate__subscription_payments__checkout -.-> crate__subscription_payments__fields
  crate__subscription_payments__checkout -.-> crate__subscription_payments__requests
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
