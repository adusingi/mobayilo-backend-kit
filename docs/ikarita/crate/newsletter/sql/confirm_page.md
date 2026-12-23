---
type: Part
title: "module newsletter::sql::confirm_page"
description: "The read of the confirm page (`GET`): it changes nothing, and it tells the page at once whether to ask, to say \"already confirmed\", or to say that the link does not work."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `newsletter`](../../newsletter.md) › [module `newsletter::sql`](../sql.md) › module `newsletter::sql::confirm_page`

# module `newsletter::sql::confirm_page`

- Kind: module
- Code: [`crates/newsletter/src/sql/confirm_page.rs`](../../../../../crates/newsletter/src/sql/confirm_page.rs)

## What it does

> The read of the confirm page (`GET`): it changes nothing, and it tells
> the page at once whether to ask, to say "already confirmed", or to say
> that the link does not work.

## Entry points and pages

None.

## Uses

- [module `newsletter::sql::confirm`](confirm.md) · approximate · `use` line · [`crates/newsletter/src/sql/confirm_page.rs:5`](../../../../../crates/newsletter/src/sql/confirm_page.rs#L5)
- [module `newsletter::subscription`](../subscription.md) · approximate · `use` line · [`crates/newsletter/src/sql/confirm_page.rs:7`](../../../../../crates/newsletter/src/sql/confirm_page.rs#L7)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__newsletter__sql__confirm["module confirm"]
  crate__newsletter__sql__confirm_Upage["module confirm_page"]:::this
  crate__newsletter__subscription["module subscription"]:::outside
  crate__newsletter__sql__confirm_Upage -.-> crate__newsletter__sql__confirm
  crate__newsletter__sql__confirm_Upage -.-> crate__newsletter__subscription
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
