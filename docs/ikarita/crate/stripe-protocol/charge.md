---
type: Part
title: "module stripe-protocol::charge"
description: "Refund, failed-refund and dispute facts, keyed by the PaymentIntent."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `stripe-protocol`](../stripe-protocol.md) › module `stripe-protocol::charge`

# module `stripe-protocol::charge`

- Kind: module
- Code: [`crates/stripe-protocol/src/charge.rs`](../../../../crates/stripe-protocol/src/charge.rs)

## What it does

> Refund, failed-refund and dispute facts, keyed by the PaymentIntent.
>
> These objects carry no reliable ownership marker, so they are matched to
> a purchase by `payment_intent` only, and they are read leniently: an
> object without a PaymentIntent is not ours (ignored), and an object of a
> shape this crate does not support becomes [`ChargeChange::Unsupported`]
> instead of an error. Strict meaning is applied only after the host's own
> purchase row matched the payment (in the SQL contract).

## Entry points and pages

None.

## Uses

- [module `stripe-protocol::checkout`](checkout.md) · approximate · `use` line · [`crates/stripe-protocol/src/charge.rs:10`](../../../../crates/stripe-protocol/src/charge.rs#L10)
- [module `stripe-protocol::json`](json.md) · approximate · `use` line · [`crates/stripe-protocol/src/charge.rs:11`](../../../../crates/stripe-protocol/src/charge.rs#L11)

## Used by

- [module `stripe-protocol::topup`](topup.md) · approximate · `use` line · [`crates/stripe-protocol/src/topup.rs:4`](../../../../crates/stripe-protocol/src/topup.rs#L4)

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol__charge["module charge"]:::this
  crate__stripe_protocol__checkout["module checkout"]
  crate__stripe_protocol__json["module json"]
  crate__stripe_protocol__topup["module topup"]
  crate__stripe_protocol__charge -.-> crate__stripe_protocol__checkout
  crate__stripe_protocol__charge -.-> crate__stripe_protocol__json
  crate__stripe_protocol__topup -.-> crate__stripe_protocol__charge
  classDef this stroke-width:3px
```
