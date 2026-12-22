---
type: Part
title: "module mail-delivery::message"
description: "Private message content and its validation."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `mail-delivery`](../mail-delivery.md) › module `mail-delivery::message`

# module `mail-delivery::message`

- Kind: module
- Code: [`crates/mail-delivery/src/message.rs`](../../../../crates/mail-delivery/src/message.rs)

## What it does

> Private message content and its validation.

## Entry points and pages

None.

## Uses

- [module `mail-delivery::display`](display.md) · approximate · `use` line · [`crates/mail-delivery/src/message.rs:4`](../../../../crates/mail-delivery/src/message.rs#L4)
- [module `mail-delivery::mailbox`](mailbox.md) · approximate · `use` line · [`crates/mail-delivery/src/message.rs:5`](../../../../crates/mail-delivery/src/message.rs#L5)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__mail_delivery__display["module display"]
  crate__mail_delivery__mailbox["module mailbox"]
  crate__mail_delivery__message["module message"]:::this
  crate__mail_delivery__message -.-> crate__mail_delivery__display
  crate__mail_delivery__message -.-> crate__mail_delivery__mailbox
  classDef this stroke-width:3px
```
