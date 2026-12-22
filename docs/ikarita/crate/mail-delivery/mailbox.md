---
type: Part
title: "module mail-delivery::mailbox"
description: "Mailbox and opaque identifier checks."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `mail-delivery`](../mail-delivery.md) › module `mail-delivery::mailbox`

# module `mail-delivery::mailbox`

- Kind: module
- Code: [`crates/mail-delivery/src/mailbox.rs`](../../../../crates/mail-delivery/src/mailbox.rs)

## What it does

> Mailbox and opaque identifier checks. They accept only canonical ASCII
> values and reject synthetic domains, so a production send never targets
> `localhost`, `.test` or `.invalid`.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `mail-delivery::message`](message.md) · approximate · `use` line · [`crates/mail-delivery/src/message.rs:5`](../../../../crates/mail-delivery/src/message.rs#L5)
- [module `mail-delivery::request`](request.md) · approximate · `use` line · [`crates/mail-delivery/src/request.rs:5`](../../../../crates/mail-delivery/src/request.rs#L5)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__mail_delivery__mailbox["module mailbox"]:::this
  crate__mail_delivery__message["module message"]
  crate__mail_delivery__request["module request"]
  crate__mail_delivery__message -.-> crate__mail_delivery__mailbox
  crate__mail_delivery__request -.-> crate__mail_delivery__mailbox
  classDef this stroke-width:3px
```
