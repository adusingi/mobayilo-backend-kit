---
type: Part
title: "module stripe-protocol::lookup"
description: "Answers to the host's own authenticated API calls: a Checkout Session (creation or lookup) and the account."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `stripe-protocol`](../stripe-protocol.md) › module `stripe-protocol::lookup`

# module `stripe-protocol::lookup`

- Kind: module
- Code: [`crates/stripe-protocol/src/lookup.rs`](../../../../crates/stripe-protocol/src/lookup.rs)

## What it does

> Answers to the host's own authenticated API calls: a Checkout Session
> (creation or lookup) and the account.

## Entry points and pages

None.

## Uses

- [module `stripe-protocol::json`](json.md) · approximate · `use` line · [`crates/stripe-protocol/src/lookup.rs:4`](../../../../crates/stripe-protocol/src/lookup.rs#L4)
- [module `stripe-protocol::topup_object`](topup_object.md) · approximate · `use` line · [`crates/stripe-protocol/src/lookup.rs:5`](../../../../crates/stripe-protocol/src/lookup.rs#L5)

Indirect: 1 more part, through the parts above.

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol__json["module json"]
  crate__stripe_protocol__lookup["module lookup"]:::this
  crate__stripe_protocol__topup_Uobject["module topup_object"]
  crate__stripe_protocol__lookup -.-> crate__stripe_protocol__json
  crate__stripe_protocol__lookup -.-> crate__stripe_protocol__topup_Uobject
  classDef this stroke-width:3px
```
