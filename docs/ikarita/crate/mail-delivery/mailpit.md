---
type: Part
title: "module mail-delivery::mailpit"
description: "Mailpit configuration and request body (development and tests only)."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `mail-delivery`](../mail-delivery.md) › module `mail-delivery::mailpit`

# module `mail-delivery::mailpit`

- Kind: module
- Code: [`crates/mail-delivery/src/mailpit.rs`](../../../../crates/mail-delivery/src/mailpit.rs)

## What it does

> Mailpit configuration and request body (development and tests only).

## Entry points and pages

None.

## Uses

- [module `mail-delivery::endpoint`](endpoint.md) · approximate · `use` line · [`crates/mail-delivery/src/mailpit.rs:3`](../../../../crates/mail-delivery/src/mailpit.rs#L3)
- [module `mail-delivery::request`](request.md) · approximate · `use` line · [`crates/mail-delivery/src/mailpit.rs:5`](../../../../crates/mail-delivery/src/mailpit.rs#L5)

Indirect: 3 more parts, through the parts above.

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__mail_delivery__endpoint["module endpoint"]
  crate__mail_delivery__mailpit["module mailpit"]:::this
  crate__mail_delivery__request["module request"]
  crate__mail_delivery__mailpit -.-> crate__mail_delivery__endpoint
  crate__mail_delivery__mailpit -.-> crate__mail_delivery__request
  classDef this stroke-width:3px
```
