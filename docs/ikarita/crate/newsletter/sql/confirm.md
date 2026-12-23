---
type: Part
title: "module newsletter::sql::confirm"
description: "The confirm batch, its policy, and the reader of its results."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `newsletter`](../../newsletter.md) › [module `newsletter::sql`](../sql.md) › module `newsletter::sql::confirm`

# module `newsletter::sql::confirm`

- Kind: module
- Code: [`crates/newsletter/src/sql/confirm.rs`](../../../../../crates/newsletter/src/sql/confirm.rs)

## What it does

> The confirm batch, its policy, and the reader of its results.

## Entry points and pages

None.

## Uses

- [module `newsletter::subscription`](../subscription.md) · approximate · `use` line · [`crates/newsletter/src/sql/confirm.rs:4`](../../../../../crates/newsletter/src/sql/confirm.rs#L4)

## Used by

- [module `newsletter::sql::confirm_page`](confirm_page.md) · approximate · `use` line · [`crates/newsletter/src/sql/confirm_page.rs:5`](../../../../../crates/newsletter/src/sql/confirm_page.rs#L5)

## Neighbours

```mermaid
flowchart TB
  crate__newsletter__sql__confirm["module confirm"]:::this
  crate__newsletter__sql__confirm_Upage["module confirm_page"]
  crate__newsletter__subscription["module subscription"]:::outside
  crate__newsletter__sql__confirm -.-> crate__newsletter__subscription
  crate__newsletter__sql__confirm_Upage -.-> crate__newsletter__sql__confirm
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
