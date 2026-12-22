---
type: Part
title: "module passwordless-email::layout"
description: "The one look of the sign-in email: text and HTML with the same content."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `passwordless-email`](../passwordless-email.md) › module `passwordless-email::layout`

# module `passwordless-email::layout`

- Kind: module
- Code: [`crates/passwordless-email/src/layout.rs`](../../../../crates/passwordless-email/src/layout.rs)

## What it does

> The one look of the sign-in email: text and HTML with the same content.
> Only the proof part and the lifetime sentence differ between the email
> with a code and the link-only email.

## Entry points and pages

None.

## Uses

- [module `passwordless-email::check`](check.md) · approximate · `use` line · [`crates/passwordless-email/src/layout.rs:5`](../../../../crates/passwordless-email/src/layout.rs#L5)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__passwordless_email__check["module check"]
  crate__passwordless_email__layout["module layout"]:::this
  crate__passwordless_email__layout -.-> crate__passwordless_email__check
  classDef this stroke-width:3px
```
