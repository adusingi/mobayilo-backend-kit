---
type: Part
title: "module forms::receive"
description: "The layers of one `POST` in their order, and the typed answer: `Accepted` or a `Refusal`."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `forms`](../forms.md) › module `forms::receive`

# module `forms::receive`

- Kind: module
- Code: [`crates/forms/src/receive.rs`](../../../../crates/forms/src/receive.rs)

## What it does

> The layers of one `POST` in their order, and the typed answer:
> [`Accepted`] or a [`Refusal`].

## Entry points and pages

None.

## Uses

- [module `forms::entry`](entry.md) · approximate · `use` line, path in the code · [`crates/forms/src/receive.rs:4`](../../../../crates/forms/src/receive.rs#L4)
- [module `forms::read`](read.md) · approximate · `use` line, path in the code · [`crates/forms/src/receive.rs:5`](../../../../crates/forms/src/receive.rs#L5)
- [module `forms::stamp`](stamp.md) · approximate · `use` line, path in the code · [`crates/forms/src/receive.rs:6`](../../../../crates/forms/src/receive.rs#L6)

Indirect: 4 more parts, through the parts above.

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__forms__entry["module entry"]
  crate__forms__read["module read"]
  crate__forms__receive["module receive"]:::this
  crate__forms__stamp["module stamp"]
  crate__forms__receive -.-> crate__forms__entry
  crate__forms__receive -.-> crate__forms__read
  crate__forms__receive -.-> crate__forms__stamp
  classDef this stroke-width:3px
```
