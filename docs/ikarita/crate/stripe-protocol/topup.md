---
type: Part
title: "module stripe-protocol::topup"
description: "One-time top-up facts from verified webhooks (the host's own session lookups are in `lookup`)."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `stripe-protocol`](../stripe-protocol.md) › module `stripe-protocol::topup`

# module `stripe-protocol::topup`

- Kind: module
- Code: [`crates/stripe-protocol/src/topup.rs`](../../../../crates/stripe-protocol/src/topup.rs)

## What it does

> One-time top-up facts from verified webhooks (the host's own session
> lookups are in `lookup`).

## Entry points and pages

None.

## Uses

- [module `stripe-protocol::charge`](charge.md) · approximate · `use` line · [`crates/stripe-protocol/src/topup.rs:4`](../../../../crates/stripe-protocol/src/topup.rs#L4)
- [module `stripe-protocol::topup_object`](topup_object.md) · approximate · `use` line · [`crates/stripe-protocol/src/topup.rs:5`](../../../../crates/stripe-protocol/src/topup.rs#L5)

Indirect: 2 more parts, through the parts above.

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol__charge["module charge"]
  crate__stripe_protocol__topup["module topup"]:::this
  crate__stripe_protocol__topup_Uobject["module topup_object"]
  crate__stripe_protocol__topup -.-> crate__stripe_protocol__charge
  crate__stripe_protocol__topup -.-> crate__stripe_protocol__topup_Uobject
  classDef this stroke-width:3px
```
