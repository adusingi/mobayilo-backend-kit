---
type: Part
title: "module stripe-protocol::json"
description: "Small JSON field readers that map a missing or wrong field to an error."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `stripe-protocol`](../stripe-protocol.md) › module `stripe-protocol::json`

# module `stripe-protocol::json`

- Kind: module
- Code: [`crates/stripe-protocol/src/json.rs`](../../../../crates/stripe-protocol/src/json.rs)

## What it does

> Small JSON field readers that map a missing or wrong field to an error.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `stripe-protocol::charge`](charge.md) · approximate · `use` line · [`crates/stripe-protocol/src/charge.rs:11`](../../../../crates/stripe-protocol/src/charge.rs#L11)
- [module `stripe-protocol::envelope`](envelope.md) · approximate · `use` line · [`crates/stripe-protocol/src/envelope.rs:3`](../../../../crates/stripe-protocol/src/envelope.rs#L3)
- [module `stripe-protocol::lookup`](lookup.md) · approximate · `use` line · [`crates/stripe-protocol/src/lookup.rs:4`](../../../../crates/stripe-protocol/src/lookup.rs#L4)
- [module `stripe-protocol::topup_object`](topup_object.md) · approximate · `use` line · [`crates/stripe-protocol/src/topup_object.rs:4`](../../../../crates/stripe-protocol/src/topup_object.rs#L4)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol__charge["module charge"]
  crate__stripe_protocol__envelope["module envelope"]
  crate__stripe_protocol__json["module json"]:::this
  crate__stripe_protocol__lookup["module lookup"]
  crate__stripe_protocol__topup_Uobject["module topup_object"]
  crate__stripe_protocol__charge -.-> crate__stripe_protocol__json
  crate__stripe_protocol__envelope -.-> crate__stripe_protocol__json
  crate__stripe_protocol__lookup -.-> crate__stripe_protocol__json
  crate__stripe_protocol__topup_Uobject -.-> crate__stripe_protocol__json
  classDef this stroke-width:3px
```
