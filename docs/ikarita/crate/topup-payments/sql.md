---
type: Part
title: "module topup-payments::sql"
description: "The storage contract for Cloudflare D1 and SQLite."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `topup-payments`](../topup-payments.md) › module `topup-payments::sql`

# module `topup-payments::sql`

- Kind: module
- Code: [`crates/topup-payments/src/sql/mod.rs`](../../../../crates/topup-payments/src/sql/mod.rs)

## What it does

> The storage contract for Cloudflare D1 and SQLite.
>
> The crate does no I/O. This module gives the schema ([`SCHEMA`]), every
> statement as a documented constant, and functions that pair a statement
> with its parameters in order. A host runs them with its own driver.
>
> The rules that make exactly-once credit hold without an interactive
> transaction (D1 has none):
>
> - Every event becomes ONE [`Batch`]: on D1 one `batch()` call, on SQLite
>   one transaction. A batch is atomic, and the host does not branch inside
>   it, so deliveries can interleave only between batches.
> - The guard is on the purchase row, not on the event id: `granted_units`
>   is moved to the entitlement (view `topup_entitlements`) by one guarded
>   `UPDATE`, and the ledger entry is keyed by `(purchase_id, seq)`. A
>   Stripe retry, a second event type for the same payment and an API
>   lookup therefore credit at most once, in any order and in parallel.
> - Refunds and disputes are stored by PaymentIntent even before a
>   purchase has bound it, and the entitlement reads them; so a refund that
>   arrives before the completion withholds the credit (finding M1).
> - The host never decides a credit itself: it reads the ledger entries
>   that the last statement returns.
>
> - An operator releases a held credit (an unsupported refund or dispute
>   shape) with [`release_charge_hold`], after checking the charge in
>   Stripe; [`SELECT_HELD_PURCHASES`] lists the held purchases. The
>   release is refused while a dispute of the payment is open; an
>   operator closes a dispute that no readable event closed with
>   [`resolve_dispute`] (P-L3).
> - [`prune`] deletes old receipts; it never deletes a purchase, a
>   ledger entry or a refund, dispute or failed-refund row (P-M1).
>
> The contract is for Cloudflare D1 and SQLite. PostgreSQL is not
> supported in this release.
>
> Parameters are numbered (`?1`, `?2`, ...); each statement binds exactly
> the highest number it uses.

## Entry points and pages

None.

## Uses

- [crate `stripe-protocol`](../stripe-protocol.md) · approximate · 6 relations of parts inside · [`crates/topup-payments/src/sql/mod.rs:57`](../../../../crates/topup-payments/src/sql/mod.rs#L57)
- [module `topup-payments::purchase`](purchase.md) · approximate · 3 relations of parts inside · [`crates/topup-payments/src/sql/plan.rs:8`](../../../../crates/topup-payments/src/sql/plan.rs#L8)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol("crate stripe-protocol · library"):::outside
  crate__topup_payments__purchase["module purchase"]
  crate__topup_payments__sql["module sql"]:::this
  crate__topup_payments__sql -.-> crate__stripe_protocol
  crate__topup_payments__sql -.-> crate__topup_payments__purchase
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```

## Inside

This part has 5 parts inside, 2 related parts outside and 9 relations.

```mermaid
flowchart TB
  crate__stripe_protocol("crate stripe-protocol · library"):::outside
  crate__topup_payments__purchase["module purchase"]:::outside
  subgraph crate__topup_payments__sql ["module sql"]
    crate__topup_payments__sql__plan["module plan"]
    crate__topup_payments__sql__prune["module prune"]
    crate__topup_payments__sql__review["module review"]
    crate__topup_payments__sql__schema["module schema"]
    crate__topup_payments__sql__statements["module statements"]
  end
  crate__topup_payments__sql__plan -.-> crate__stripe_protocol
  crate__topup_payments__sql__plan -.-> crate__topup_payments__purchase
  crate__topup_payments__sql__plan -.-> crate__topup_payments__sql__statements
  crate__topup_payments__sql__prune -.-> crate__stripe_protocol
  crate__topup_payments__sql__prune -.-> crate__topup_payments__purchase
  crate__topup_payments__sql__prune -.-> crate__topup_payments__sql__plan
  crate__topup_payments__sql__review -.-> crate__stripe_protocol
  crate__topup_payments__sql__review -.-> crate__topup_payments__purchase
  crate__topup_payments__sql__review -.-> crate__topup_payments__sql__plan
  classDef outside stroke-dasharray:4 3
```

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `topup-payments::sql::prune`](sql/prune.md) · Prune statements for rows that exactly-once credit no longer needs (finding R-N4). · uses 3, used by 0
- [module `topup-payments::sql::review`](sql/review.md) · Operator statements: list the purchases whose credit is held, release a hold after an operator checked the charge in Stripe (R-L2), and close a dispute that no readable event closed (P-L3). · uses 3, used by 0
- [module `topup-payments::sql::schema`](sql/schema.md) · The schema of the storage contract. · uses 0, used by 0

### Row 2

- [module `topup-payments::sql::plan`](sql/plan.md) · Statement builders: one batch per verified event or lookup. · uses 3, used by 2
- [module `topup-payments::sql::statements`](sql/statements.md) · The statements of the storage contract, as documented constants. · uses 0, used by 1
