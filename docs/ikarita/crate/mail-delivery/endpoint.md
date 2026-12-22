---
type: Part
title: "module mail-delivery::endpoint"
description: "Strict endpoint parsing."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `mail-delivery`](../mail-delivery.md) › module `mail-delivery::endpoint`

# module `mail-delivery::endpoint`

- Kind: module
- Code: [`crates/mail-delivery/src/endpoint.rs`](../../../../crates/mail-delivery/src/endpoint.rs)

## What it does

> Strict endpoint parsing. An endpoint is configuration, so it is checked
> against a small allowlist instead of a general URL parser: `https` (or
> `http` on a loopback host), a lowercase host, an optional port and a plain
> path. User info, query, fragment, percent escapes and dot segments are
> refused, so a credential can never sit in the URL and a host cannot be
> disguised.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `mail-delivery::mailpit`](mailpit.md) · approximate · `use` line · [`crates/mail-delivery/src/mailpit.rs:3`](../../../../crates/mail-delivery/src/mailpit.rs#L3)

## Neighbours

```mermaid
flowchart TB
  crate__mail_delivery__endpoint["module endpoint"]:::this
  crate__mail_delivery__mailpit["module mailpit"]
  crate__mail_delivery__mailpit -.-> crate__mail_delivery__endpoint
  classDef this stroke-width:3px
```
