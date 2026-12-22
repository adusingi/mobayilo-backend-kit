---
type: Part
title: "module mail-delivery::response"
description: "Classification of one provider response into a delivery outcome."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `mail-delivery`](../mail-delivery.md) › module `mail-delivery::response`

# module `mail-delivery::response`

- Kind: module
- Code: [`crates/mail-delivery/src/response.rs`](../../../../crates/mail-delivery/src/response.rs)

## What it does

> Classification of one provider response into a delivery outcome.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `mail-delivery::request`](request.md) · approximate · `use` line · [`crates/mail-delivery/src/request.rs:6`](../../../../crates/mail-delivery/src/request.rs#L6)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__mail_delivery__request["module request"]
  crate__mail_delivery__response["module response"]:::this
  crate__mail_delivery__request -.-> crate__mail_delivery__response
  classDef this stroke-width:3px
```
