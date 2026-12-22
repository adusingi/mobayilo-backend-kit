---
type: Part
title: "module subscription-payments::sql::upsert"
description: "The one write of a fetched subscription state, and its ordering rule."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `subscription-payments`](../../subscription-payments.md) › [module `subscription-payments::sql`](../sql.md) › module `subscription-payments::sql::upsert`

# module `subscription-payments::sql::upsert`

- Kind: module
- Code: [`crates/subscription-payments/src/sql/upsert.rs`](../../../../../crates/subscription-payments/src/sql/upsert.rs)

## What it does

> The one write of a fetched subscription state, and its ordering rule.
>
> Stripe's subscription object has no version number, and host clocks
> disagree between machines, so the order of two fetches is decided by
> two kinds of facts only:
>
> - **The row's `revision`, read before the fetch.** Every write adds 1.
>   If the revision is unchanged when the batch runs, no write committed
>   between the read and the batch. Every committed state was fetched
>   before its own commit, so before the read, so before this fetch: this
>   fetch is the newest, and it is stored as settled.
> - **Facts of Stripe's state graph.** A terminal status is final; nothing
>   returns to `incomplete`; `current_period_start` only moves forward.
>
> When neither decides (another write committed in between, same period,
> different state), the stored row is kept and marked `unsettled`.
> [`crate::access`] then answers `RefreshFirst`, never `Denied`, and a
> refresh (a new read, fetch and batch) settles it.

## Entry points and pages

None.

## Uses

None.

## Used by

None.

## Neighbours

None.
