---
type: Part
title: "module passwordless-auth::request"
description: "Parsing of the raw request parts of the link confirm flow (review 10, finding L3): the query string of the `GET`, the form body of the `POST` (`application/x-www-form-urlencoded`) and the `Cookie` header."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `passwordless-auth`](../passwordless-auth.md) › module `passwordless-auth::request`

# module `passwordless-auth::request`

- Kind: module
- Code: [`crates/passwordless-auth/src/request.rs`](../../../../crates/passwordless-auth/src/request.rs)

## What it does

> Parsing of the raw request parts of the link confirm flow (review 10,
> finding L3): the query string of the `GET`, the form body of the `POST`
> (`application/x-www-form-urlencoded`) and the `Cookie` header. The crate
> reads them itself, so a host cannot take a value from the wrong place by
> accident.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `passwordless-auth::sql`](sql.md) · approximate · 1 relation of a part inside · [`crates/passwordless-auth/src/sql/confirm.rs:8`](../../../../crates/passwordless-auth/src/sql/confirm.rs#L8)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__passwordless_auth__request["module request"]:::this
  crate__passwordless_auth__sql["module sql"]
  crate__passwordless_auth__sql -.-> crate__passwordless_auth__request
  classDef this stroke-width:3px
```
