---
type: Part
title: "module forms::entry"
description: "What a person typed (`Entry`), what is wrong with it (`Problem`), and the checked values (`Checked`)."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `forms`](../forms.md) › module `forms::entry`

# module `forms::entry`

- Kind: module
- Code: [`crates/forms/src/entry.rs`](../../../../crates/forms/src/entry.rs)

## What it does

> What a person typed ([`Entry`]), what is wrong with it ([`Problem`]),
> and the checked values ([`Checked`]). No `Debug` output shows a value:
> it can hold a name, an address or a message.

## Entry points and pages

None.

## Uses

- [module `forms::definition`](definition.md) · approximate · `use` line, path in the code · [`crates/forms/src/entry.rs:6`](../../../../crates/forms/src/entry.rs#L6)

## Used by

- [module `forms::html`](html.md) · approximate · `use` line · [`crates/forms/src/html.rs:7`](../../../../crates/forms/src/html.rs#L7)
- [module `forms::read`](read.md) · approximate · `use` line, path in the code · [`crates/forms/src/read.rs:4`](../../../../crates/forms/src/read.rs#L4)
- [module `forms::receive`](receive.md) · approximate · `use` line, path in the code · [`crates/forms/src/receive.rs:4`](../../../../crates/forms/src/receive.rs#L4)

## Neighbours

```mermaid
flowchart TB
  crate__forms__definition["module definition"]
  crate__forms__entry["module entry"]:::this
  crate__forms__html["module html"]
  crate__forms__read["module read"]
  crate__forms__receive["module receive"]
  crate__forms__entry -.-> crate__forms__definition
  crate__forms__html -.-> crate__forms__entry
  crate__forms__read -.-> crate__forms__entry
  crate__forms__receive -.-> crate__forms__entry
  classDef this stroke-width:3px
```
