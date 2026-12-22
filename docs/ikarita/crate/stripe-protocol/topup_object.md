---
type: Part
title: "module stripe-protocol::topup_object"
description: "Readers of Checkout Session and Charge objects inside a top-up event."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `stripe-protocol`](../stripe-protocol.md) › module `stripe-protocol::topup_object`

# module `stripe-protocol::topup_object`

- Kind: module
- Code: [`crates/stripe-protocol/src/topup_object.rs`](../../../../crates/stripe-protocol/src/topup_object.rs)

## What it does

> Readers of Checkout Session and Charge objects inside a top-up event.

## Entry points and pages

None.

## Uses

- [module `stripe-protocol::checkout`](checkout.md) · approximate · `use` line · [`crates/stripe-protocol/src/topup_object.rs:3`](../../../../crates/stripe-protocol/src/topup_object.rs#L3)
- [module `stripe-protocol::json`](json.md) · approximate · `use` line · [`crates/stripe-protocol/src/topup_object.rs:4`](../../../../crates/stripe-protocol/src/topup_object.rs#L4)

## Used by

- [module `stripe-protocol::lookup`](lookup.md) · approximate · `use` line · [`crates/stripe-protocol/src/lookup.rs:5`](../../../../crates/stripe-protocol/src/lookup.rs#L5)
- [module `stripe-protocol::topup`](topup.md) · approximate · `use` line · [`crates/stripe-protocol/src/topup.rs:5`](../../../../crates/stripe-protocol/src/topup.rs#L5)

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol__checkout["module checkout"]
  crate__stripe_protocol__json["module json"]
  crate__stripe_protocol__lookup["module lookup"]
  crate__stripe_protocol__topup["module topup"]
  crate__stripe_protocol__topup_Uobject["module topup_object"]:::this
  crate__stripe_protocol__lookup -.-> crate__stripe_protocol__topup_Uobject
  crate__stripe_protocol__topup -.-> crate__stripe_protocol__topup_Uobject
  crate__stripe_protocol__topup_Uobject -.-> crate__stripe_protocol__checkout
  crate__stripe_protocol__topup_Uobject -.-> crate__stripe_protocol__json
  classDef this stroke-width:3px
```
