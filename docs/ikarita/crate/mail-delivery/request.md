---
type: Part
title: "module mail-delivery::request"
description: "The prepared HTTP request that a host sends with its own client, and the checks that every provider shares."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `mail-delivery`](../mail-delivery.md) › module `mail-delivery::request`

# module `mail-delivery::request`

- Kind: module
- Code: [`crates/mail-delivery/src/request.rs`](../../../../crates/mail-delivery/src/request.rs)

## What it does

> The prepared HTTP request that a host sends with its own client, and the
> checks that every provider shares.

## Entry points and pages

None.

## Uses

- [module `mail-delivery::display`](display.md) · approximate · `use` line · [`crates/mail-delivery/src/request.rs:4`](../../../../crates/mail-delivery/src/request.rs#L4)
- [module `mail-delivery::mailbox`](mailbox.md) · approximate · `use` line · [`crates/mail-delivery/src/request.rs:5`](../../../../crates/mail-delivery/src/request.rs#L5)
- [module `mail-delivery::response`](response.md) · approximate · `use` line · [`crates/mail-delivery/src/request.rs:6`](../../../../crates/mail-delivery/src/request.rs#L6)

## Used by

- [module `mail-delivery::mailpit`](mailpit.md) · approximate · `use` line · [`crates/mail-delivery/src/mailpit.rs:5`](../../../../crates/mail-delivery/src/mailpit.rs#L5)
- [module `mail-delivery::zeptomail`](zeptomail.md) · approximate · `use` line · [`crates/mail-delivery/src/zeptomail.rs:4`](../../../../crates/mail-delivery/src/zeptomail.rs#L4)

## Neighbours

```mermaid
flowchart TB
  crate__mail_delivery__display["module display"]
  crate__mail_delivery__mailbox["module mailbox"]
  crate__mail_delivery__mailpit["module mailpit"]
  crate__mail_delivery__request["module request"]:::this
  crate__mail_delivery__response["module response"]
  crate__mail_delivery__zeptomail["module zeptomail"]
  crate__mail_delivery__mailpit -.-> crate__mail_delivery__request
  crate__mail_delivery__request -.-> crate__mail_delivery__display
  crate__mail_delivery__request -.-> crate__mail_delivery__mailbox
  crate__mail_delivery__request -.-> crate__mail_delivery__response
  crate__mail_delivery__zeptomail -.-> crate__mail_delivery__request
  classDef this stroke-width:3px
```
