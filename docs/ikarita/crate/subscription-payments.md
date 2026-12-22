---
type: Part
title: "crate subscription-payments"
description: "Runtime-neutral Stripe monthly-subscription checkout and lifecycle decisions."
x-ikarita-format: "1"
---

[Map](../README.md) › crate `subscription-payments`

# crate `subscription-payments`

- Kind: crate
- Output: library
- Code: [`crates/subscription-payments/src/lib.rs`](../../../crates/subscription-payments/src/lib.rs)

## What it does

The `description` in `Cargo.toml`: Runtime-neutral Stripe monthly-subscription checkout and lifecycle decisions.

The doc comment:

> Runtime-neutral monthly-subscription checkout and lifecycle decisions.
>
> Hosts own transport, credentials, clocks, their database driver, beta
> grants, identifiers, prices and trial duration. This crate pins
> subscription facts to Stripe `2026-08-26.dahlia`. Since
> `2025-03-31.basil` the billing period end is on the subscription item
> rather than the subscription, and since `2025-09-30.clover` subscriptions
> made by Checkout use flexible billing mode. One monthly price with
> quantity one reads the same facts in either mode.
>
> A webhook is handled in three steps: [`verify_subscription_event`]
> (signature and ids, nothing from the database), the host's own customer
> row ([`sql::select_customer`], read into a [`CustomerBinding`]) and a
> fresh [`FetchedSubscription`] from the lookup made from that binding,
> then the pure [`decide_lifecycle`], whose batch is the [`sql`]
> contract. [`decide_refresh`] does the same without an event.
>
> Modules: `fact` parses subscription objects, `binding` reads the
> customer row and makes the lookup, `lookup` reads the answers to the
> host's own requests, `event` verifies webhooks, `lifecycle` decides,
> `refresh` decides a refresh, `access` is the access rule, `requests`
> builds provider requests, `checkout` plans the customer and Checkout
> steps, [`sql`] stores state.

## Entry points and pages

None.

## Uses

- [crate `stripe-protocol`](stripe-protocol.md) · exact · Cargo dependency, `use` line, path in the code, and 9 relations of parts inside · [`crates/subscription-payments/Cargo.toml:14`](../../../crates/subscription-payments/Cargo.toml#L14)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol("crate stripe-protocol · library")
  crate__subscription_payments("crate subscription-payments · library"):::this
  crate__subscription_payments --> crate__stripe_protocol
  classDef this stroke-width:3px
```

## Inside

This part has 11 parts inside, 1 related part outside and 25 relations.

The picture is too large for this page. Run `ikarita open` to see it in the interactive page.

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `subscription-payments::access`](subscription-payments/access.md) · The host's stored subscription rows and the access rule. · uses 0, used by 0
- [module `subscription-payments::checkout`](subscription-payments/checkout.md) · Planning of the customer and Checkout steps, without granting access. · uses 3, used by 0
- [module `subscription-payments::refresh`](subscription-payments/refresh.md) · A refresh without an event: when `crate::access` answered `RefreshFirst`, or a batch left the row unsettled (finding P-L2). · uses 4, used by 0

### Row 2

- [module `subscription-payments::binding`](subscription-payments/binding.md) · The host's customer row and the subscription's `revision`, read in ONE statement before the fetch, and the lookup request made from it (finding P-L1). · uses 3, used by 1
- [module `subscription-payments::lifecycle`](subscription-payments/lifecycle.md) · Step 3 of a subscription webhook: a pure decision that compares the verified event and the fresh subscription with the host's own row. · uses 2, used by 1
- [module `subscription-payments::lookup`](subscription-payments/lookup.md) · The fresh subscription state: built only from Stripe's answer to a request that the host sent itself. · uses 4, used by 1

### Row 3

- [module `subscription-payments::event`](subscription-payments/event.md) · Step 1 of a subscription webhook: verify the signature and read the verified ids, before any lookup of the host's own rows. · uses 2, used by 1
- [module `subscription-payments::fact`](subscription-payments/fact.md) · Subscription facts: parsing and validation under the Dahlia schema. · uses 1, used by 1
- [module `subscription-payments::fields`](subscription-payments/fields.md) · Field checks and JSON readers shared by the modules. · uses 1, used by 8
- [module `subscription-payments::requests`](subscription-payments/requests.md) · Provider requests: customer, billing portal and subscription Checkout. · uses 2, used by 1
- [module `subscription-payments::sql`](subscription-payments/sql.md) · The storage contract for Cloudflare D1 and SQLite. · uses 3, used by 3
