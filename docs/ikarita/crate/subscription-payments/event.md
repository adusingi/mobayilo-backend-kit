---
type: Part
title: "module subscription-payments::event"
description: "Step 1 of a subscription webhook: verify the signature and read the verified ids, before any lookup of the host's own rows."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `subscription-payments`](../subscription-payments.md) › module `subscription-payments::event`

# module `subscription-payments::event`

- Kind: module
- Code: [`crates/subscription-payments/src/event.rs`](../../../../crates/subscription-payments/src/event.rs)

## What it does

> Step 1 of a subscription webhook: verify the signature and read the
> verified ids, before any lookup of the host's own rows.

## Entry points and pages

None.

## Uses

- [crate `stripe-protocol`](../stripe-protocol.md) · approximate · `use` line, path in the code · [`crates/subscription-payments/src/event.rs:7`](../../../../crates/subscription-payments/src/event.rs#L7)
- [module `subscription-payments::fields`](fields.md) · approximate · `use` line · [`crates/subscription-payments/src/event.rs:4`](../../../../crates/subscription-payments/src/event.rs#L4)

## Used by

- [module `subscription-payments::lookup`](lookup.md) · approximate · path in the code · [`crates/subscription-payments/src/lookup.rs:85`](../../../../crates/subscription-payments/src/lookup.rs#L85)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol("crate stripe-protocol · library"):::outside
  crate__subscription_payments__event["module event"]:::this
  crate__subscription_payments__fields["module fields"]
  crate__subscription_payments__lookup["module lookup"]
  crate__subscription_payments__event -.-> crate__stripe_protocol
  crate__subscription_payments__event -.-> crate__subscription_payments__fields
  crate__subscription_payments__lookup -.-> crate__subscription_payments__event
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
