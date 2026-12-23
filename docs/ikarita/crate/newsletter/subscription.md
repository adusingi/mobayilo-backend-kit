---
type: Part
title: "module newsletter::subscription"
description: "The checked input of one subscribe: the list, the address, the name, the consent version and the source."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `newsletter`](../newsletter.md) › module `newsletter::subscription`

# module `newsletter::subscription`

- Kind: module
- Code: [`crates/newsletter/src/subscription.rs`](../../../../crates/newsletter/src/subscription.rs)

## What it does

> The checked input of one subscribe: the list, the address, the name,
> the consent version and the source.

## Entry points and pages

None.

## Uses

- [crate `mail-delivery`](../mail-delivery.md) · approximate · path in the code · [`crates/newsletter/src/subscription.rs:110`](../../../../crates/newsletter/src/subscription.rs#L110)

## Used by

- [module `newsletter::link`](link.md) · approximate · `use` line · [`crates/newsletter/src/link.rs:17`](../../../../crates/newsletter/src/link.rs#L17)
- [module `newsletter::sql`](sql.md) · approximate · 2 relations of parts inside · [`crates/newsletter/src/sql/care.rs:6`](../../../../crates/newsletter/src/sql/care.rs#L6)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__mail_delivery("crate mail-delivery · library"):::outside
  crate__newsletter__link["module link"]
  crate__newsletter__sql["module sql"]
  crate__newsletter__subscription["module subscription"]:::this
  crate__newsletter__link -.-> crate__newsletter__subscription
  crate__newsletter__sql -.-> crate__newsletter__subscription
  crate__newsletter__subscription -.-> crate__mail_delivery
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
