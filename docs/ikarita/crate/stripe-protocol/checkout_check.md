---
type: Part
title: "module stripe-protocol::checkout_check"
description: "Re-checks a stored Checkout request before it is resent, and builds the lookup request of a session."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `stripe-protocol`](../stripe-protocol.md) › module `stripe-protocol::checkout_check`

# module `stripe-protocol::checkout_check`

- Kind: module
- Code: [`crates/stripe-protocol/src/checkout_check.rs`](../../../../crates/stripe-protocol/src/checkout_check.rs)

## What it does

> Re-checks a stored Checkout request before it is resent, and builds the
> lookup request of a session.

## Entry points and pages

None.

## Uses

- [module `stripe-protocol::checkout`](checkout.md) · approximate · `use` line · [`crates/stripe-protocol/src/checkout_check.rs:4`](../../../../crates/stripe-protocol/src/checkout_check.rs#L4)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol__checkout["module checkout"]
  crate__stripe_protocol__checkout_Ucheck["module checkout_check"]:::this
  crate__stripe_protocol__checkout_Ucheck -.-> crate__stripe_protocol__checkout
  classDef this stroke-width:3px
```
