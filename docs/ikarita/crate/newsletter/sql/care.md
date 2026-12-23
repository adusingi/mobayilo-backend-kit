---
type: Part
title: "module newsletter::sql::care"
description: "The statements to send and to care for a list: the confirmed subscribers in pages, the counts by state, the forget of one address, and the prune of old pending rows."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `newsletter`](../../newsletter.md) › [module `newsletter::sql`](../sql.md) › module `newsletter::sql::care`

# module `newsletter::sql::care`

- Kind: module
- Code: [`crates/newsletter/src/sql/care.rs`](../../../../../crates/newsletter/src/sql/care.rs)

## What it does

> The statements to send and to care for a list: the confirmed
> subscribers in pages, the counts by state, the forget of one address,
> and the prune of old pending rows.

## Entry points and pages

None.

## Uses

- [module `newsletter::subscription`](../subscription.md) · approximate · `use` line · [`crates/newsletter/src/sql/care.rs:6`](../../../../../crates/newsletter/src/sql/care.rs#L6)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__newsletter__sql__care["module care"]:::this
  crate__newsletter__subscription["module subscription"]:::outside
  crate__newsletter__sql__care -.-> crate__newsletter__subscription
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
