---
type: Part
title: "module subscription-payments::requests"
description: "Provider requests: customer, billing portal and subscription Checkout."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `subscription-payments`](../subscription-payments.md) › module `subscription-payments::requests`

# module `subscription-payments::requests`

- Kind: module
- Code: [`crates/subscription-payments/src/requests.rs`](../../../../crates/subscription-payments/src/requests.rs)

## What it does

> Provider requests: customer, billing portal and subscription Checkout.
>
> Every request carries the application's ownership marker, return URLs
> are paths on the configured origin (no open redirect), and idempotency
> keys are `{application}_{kind}_{attempt}`.

## Entry points and pages

None.

## Uses

- [crate `stripe-protocol`](../stripe-protocol.md) · approximate · `use` line · [`crates/subscription-payments/src/requests.rs:9`](../../../../crates/subscription-payments/src/requests.rs#L9)
- [module `subscription-payments::fields`](fields.md) · approximate · `use` line · [`crates/subscription-payments/src/requests.rs:7`](../../../../crates/subscription-payments/src/requests.rs#L7)

## Used by

- [module `subscription-payments::checkout`](checkout.md) · approximate · `use` line · [`crates/subscription-payments/src/checkout.rs:4`](../../../../crates/subscription-payments/src/checkout.rs#L4)

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol("crate stripe-protocol · library"):::outside
  crate__subscription_payments__checkout["module checkout"]
  crate__subscription_payments__fields["module fields"]
  crate__subscription_payments__requests["module requests"]:::this
  crate__subscription_payments__checkout -.-> crate__subscription_payments__requests
  crate__subscription_payments__requests -.-> crate__stripe_protocol
  crate__subscription_payments__requests -.-> crate__subscription_payments__fields
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
