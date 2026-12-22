---
type: Part
title: "module passwordless-email::check"
description: "Input checks and HTML escaping that both renderers share."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `passwordless-email`](../passwordless-email.md) › module `passwordless-email::check`

# module `passwordless-email::check`

- Kind: module
- Code: [`crates/passwordless-email/src/check.rs`](../../../../crates/passwordless-email/src/check.rs)

## What it does

> Input checks and HTML escaping that both renderers share.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `passwordless-email::layout`](layout.md) · approximate · `use` line · [`crates/passwordless-email/src/layout.rs:5`](../../../../crates/passwordless-email/src/layout.rs#L5)

## Neighbours

```mermaid
flowchart TB
  crate__passwordless_email__check["module check"]:::this
  crate__passwordless_email__layout["module layout"]
  crate__passwordless_email__layout -.-> crate__passwordless_email__check
  classDef this stroke-width:3px
```
