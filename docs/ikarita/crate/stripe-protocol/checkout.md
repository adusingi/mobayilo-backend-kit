---
type: Part
title: "module stripe-protocol::checkout"
description: "Checkout Session requests: the trusted return origin, the ownership marker, idempotency keys and the canonical creation request."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `stripe-protocol`](../stripe-protocol.md) › module `stripe-protocol::checkout`

# module `stripe-protocol::checkout`

- Kind: module
- Code: [`crates/stripe-protocol/src/checkout.rs`](../../../../crates/stripe-protocol/src/checkout.rs)

## What it does

> Checkout Session requests: the trusted return origin, the ownership
> marker, idempotency keys and the canonical creation request.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `stripe-protocol::charge`](charge.md) · approximate · `use` line · [`crates/stripe-protocol/src/charge.rs:10`](../../../../crates/stripe-protocol/src/charge.rs#L10)
- [module `stripe-protocol::checkout_check`](checkout_check.md) · approximate · `use` line · [`crates/stripe-protocol/src/checkout_check.rs:4`](../../../../crates/stripe-protocol/src/checkout_check.rs#L4)
- [module `stripe-protocol::topup_object`](topup_object.md) · approximate · `use` line · [`crates/stripe-protocol/src/topup_object.rs:3`](../../../../crates/stripe-protocol/src/topup_object.rs#L3)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol__charge["module charge"]
  crate__stripe_protocol__checkout["module checkout"]:::this
  crate__stripe_protocol__checkout_Ucheck["module checkout_check"]
  crate__stripe_protocol__topup_Uobject["module topup_object"]
  crate__stripe_protocol__charge -.-> crate__stripe_protocol__checkout
  crate__stripe_protocol__checkout_Ucheck -.-> crate__stripe_protocol__checkout
  crate__stripe_protocol__topup_Uobject -.-> crate__stripe_protocol__checkout
  classDef this stroke-width:3px
```
