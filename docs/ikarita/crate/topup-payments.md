---
type: Part
title: "crate topup-payments"
description: "Runtime-neutral lifecycle contracts for one-time Stripe credit top-ups."
x-ikarita-format: "1"
---

[Map](../README.md) › crate `topup-payments`

# crate `topup-payments`

- Kind: crate
- Output: library
- Code: [`crates/topup-payments/src/lib.rs`](../../../crates/topup-payments/src/lib.rs)

## What it does

The `description` in `Cargo.toml`: Runtime-neutral lifecycle contracts for one-time Stripe credit top-ups.

The doc comment:

> Durable, provider-neutral lifecycle contracts for one-time top-ups.
>
> The host owns authentication, account mapping, IDs, clocks, transport,
> secrets and its database driver. This crate prepares the canonical
> Checkout request, controls safe retry, and gives the exact SQL that
> stores each verified event as one atomic unit, so that a payment is
> credited at most once and a refund or dispute takes the credit back.
>
> Modules: `purchase` prepares the durable row and chooses the next
> Checkout action; [`sql`] is the storage contract for D1 and SQLite.

## Entry points and pages

None.

## Uses

- [crate `stripe-protocol`](stripe-protocol.md) · exact · Cargo dependency, `use` line, path in the code, and 7 relations of parts inside · [`crates/topup-payments/Cargo.toml:12`](../../../crates/topup-payments/Cargo.toml#L12)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol("crate stripe-protocol · library")
  crate__topup_payments("crate topup-payments · library"):::this
  crate__topup_payments --> crate__stripe_protocol
  classDef this stroke-width:3px
```

## Inside

This part has 2 parts inside, 1 related part outside and 3 relations.

```mermaid
flowchart TB
  crate__stripe_protocol("crate stripe-protocol · library"):::outside
  subgraph crate__topup_payments ["crate topup-payments · library"]
    crate__topup_payments__purchase["module purchase"]
    crate__topup_payments__sql["module sql"]
  end
  crate__topup_payments__purchase -.-> crate__stripe_protocol
  crate__topup_payments__sql -.-> crate__stripe_protocol
  crate__topup_payments__sql -.-> crate__topup_payments__purchase
  classDef outside stroke-dasharray:4 3
```

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `topup-payments::sql`](topup-payments/sql.md) · The storage contract for Cloudflare D1 and SQLite. · uses 2, used by 0

### Row 2

- [module `topup-payments::purchase`](topup-payments/purchase.md) · The durable purchase row and the safe next Checkout action. · uses 1, used by 1
