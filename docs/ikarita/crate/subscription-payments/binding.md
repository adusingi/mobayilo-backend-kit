---
type: Part
title: "module subscription-payments::binding"
description: "The host's customer row and the subscription's `revision`, read in ONE statement before the fetch, and the lookup request made from it (finding P-L1)."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `subscription-payments`](../subscription-payments.md) › module `subscription-payments::binding`

# module `subscription-payments::binding`

- Kind: module
- Code: [`crates/subscription-payments/src/binding.rs`](../../../../crates/subscription-payments/src/binding.rs)

## What it does

> The host's customer row and the subscription's `revision`, read in ONE
> statement before the fetch, and the lookup request made from it
> (finding P-L1).
>
> The safe order is the only order the types allow: a
> [`CustomerBinding`] comes only from the row of [`sql::select_customer`],
> the lookup request ([`PendingLookup`]) only from a binding, and the
> revision travels inside the request and the fetched state to the
> upsert. A host cannot send the fetch before it read the revision, nor
> pass a revision of its own choosing.

## Entry points and pages

None.

## Uses

- [crate `stripe-protocol`](../stripe-protocol.md) · approximate · `use` line, and 1 relation of a part inside · [`crates/subscription-payments/src/binding.rs:15`](../../../../crates/subscription-payments/src/binding.rs#L15)
- [module `subscription-payments::fields`](fields.md) · approximate · `use` line · [`crates/subscription-payments/src/binding.rs:12`](../../../../crates/subscription-payments/src/binding.rs#L12)
- [module `subscription-payments::sql`](sql.md) · approximate · `use` line, path in the code · [`crates/subscription-payments/src/binding.rs:13`](../../../../crates/subscription-payments/src/binding.rs#L13)

## Used by

- [module `subscription-payments::sql`](sql.md) · approximate · `use` line, path in the code · [`crates/subscription-payments/src/sql/mod.rs:14`](../../../../crates/subscription-payments/src/sql/mod.rs#L14)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol("crate stripe-protocol · library"):::outside
  crate__subscription_payments__binding["module binding"]:::this
  crate__subscription_payments__fields["module fields"]
  crate__subscription_payments__sql["module sql"]
  crate__subscription_payments__binding -.-> crate__stripe_protocol
  crate__subscription_payments__binding -.-> crate__subscription_payments__fields
  crate__subscription_payments__binding -.-> crate__subscription_payments__sql
  crate__subscription_payments__sql -.-> crate__subscription_payments__binding
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
