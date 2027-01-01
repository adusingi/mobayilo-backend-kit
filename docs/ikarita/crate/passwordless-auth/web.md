---
type: Part
title: "module passwordless-auth::web"
description: "Browser-facing helpers: the cookie headers of the sign-in flow and the same-origin check of its forms."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `passwordless-auth`](../passwordless-auth.md) › module `passwordless-auth::web`

# module `passwordless-auth::web`

- Kind: module
- Code: [`crates/passwordless-auth/src/web.rs`](../../../../crates/passwordless-auth/src/web.rs)

## What it does

> Browser-facing helpers: the cookie headers of the sign-in flow and the
> same-origin check of its forms.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `passwordless-auth::sql`](sql.md) · approximate · 1 relation of a part inside · [`crates/passwordless-auth/src/sql/confirm.rs:10`](../../../../crates/passwordless-auth/src/sql/confirm.rs#L10)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__passwordless_auth__sql["module sql"]
  crate__passwordless_auth__web["module web"]:::this
  crate__passwordless_auth__sql -.-> crate__passwordless_auth__web
  classDef this stroke-width:3px
```
