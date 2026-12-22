---
type: Part
title: "module forms::read"
description: "Reading a urlencoded `POST` body, and the checks of each field."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `forms`](../forms.md) › module `forms::read`

# module `forms::read`

- Kind: module
- Code: [`crates/forms/src/read.rs`](../../../../crates/forms/src/read.rs)

## What it does

> Reading a urlencoded `POST` body, and the checks of each field.

## Entry points and pages

None.

## Uses

- [crate `mail-delivery`](../mail-delivery.md) · approximate · path in the code · [`crates/forms/src/read.rs:140`](../../../../crates/forms/src/read.rs#L140)
- [module `forms::definition`](definition.md) · approximate · `use` line, path in the code · [`crates/forms/src/read.rs:3`](../../../../crates/forms/src/read.rs#L3)
- [module `forms::entry`](entry.md) · approximate · `use` line, path in the code · [`crates/forms/src/read.rs:4`](../../../../crates/forms/src/read.rs#L4)

## Used by

- [module `forms::receive`](receive.md) · approximate · `use` line, path in the code · [`crates/forms/src/receive.rs:5`](../../../../crates/forms/src/receive.rs#L5)

## Neighbours

```mermaid
flowchart TB
  crate__mail_delivery("crate mail-delivery · library"):::outside
  crate__forms__definition["module definition"]
  crate__forms__entry["module entry"]
  crate__forms__read["module read"]:::this
  crate__forms__receive["module receive"]
  crate__forms__read -.-> crate__mail_delivery
  crate__forms__read -.-> crate__forms__definition
  crate__forms__read -.-> crate__forms__entry
  crate__forms__receive -.-> crate__forms__read
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
