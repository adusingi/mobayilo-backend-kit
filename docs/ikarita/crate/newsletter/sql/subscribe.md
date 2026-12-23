---
type: Part
title: "module newsletter::sql::subscribe"
description: "The subscribe statement, and the reader of its result."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `newsletter`](../../newsletter.md) › [module `newsletter::sql`](../sql.md) › module `newsletter::sql::subscribe`

# module `newsletter::sql::subscribe`

- Kind: module
- Code: [`crates/newsletter/src/sql/subscribe.rs`](../../../../../crates/newsletter/src/sql/subscribe.rs)

## What it does

> The subscribe statement, and the reader of its result.

## Entry points and pages

None.

## Uses

- [module `newsletter::keys`](../keys.md) · approximate · `use` line, path in the code · [`crates/newsletter/src/sql/subscribe.rs:4`](../../../../../crates/newsletter/src/sql/subscribe.rs#L4)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__newsletter__keys["module keys"]:::outside
  crate__newsletter__sql__subscribe["module subscribe"]:::this
  crate__newsletter__sql__subscribe -.-> crate__newsletter__keys
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
