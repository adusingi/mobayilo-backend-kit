---
type: Part
title: "email service ZeptoMail"
description: "Email service."
x-ikarita-format: "1"
---

[Map](../README.md) › email service `ZeptoMail`

# email service `ZeptoMail`

- Kind: email service
- Role: outside service
- Code: [`crates/mail-delivery/src/lib.rs:55`](../../../crates/mail-delivery/src/lib.rs#L55)

## Used for

- [crate `mail-delivery`](../crate/mail-delivery.md): Prepares one transactional email request for the ZeptoMail HTTP API or a loopback Mailpit, and classifies the response; optional native transport. Address `api.zeptomail.com`.

## What it does

- Host: `api.zeptomail.com`

## Not known from the code

- Whether a key of this service is set in production. The map reads the names of variables, never their values.
- Why the app needs this service, beyond what the descriptions of its users say.
- What the app does when this service fails or has no key, and which other service can do the same job.
- How important this service is for the people who use the app.
- Whether the code calls this address in production. The map found the address as a text in the code.

## Uses

None.

## Used by

- [crate `mail-delivery`](../crate/mail-delivery.md) · approximate · address `api.zeptomail.com` · [`crates/mail-delivery/src/lib.rs:55`](../../../crates/mail-delivery/src/lib.rs#L55)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__mail_delivery("crate mail-delivery · library")
  outside_service__service_zeptomail[/"email service ZeptoMail"/]:::this
  crate__mail_delivery -.-> outside_service__service_zeptomail
  classDef this stroke-width:3px
```
