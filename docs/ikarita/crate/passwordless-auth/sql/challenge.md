---
type: Part
title: "module passwordless-auth::sql::challenge"
description: "Statements for the challenge life cycle and the signed-in session."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `passwordless-auth`](../../passwordless-auth.md) › [module `passwordless-auth::sql`](../sql.md) › module `passwordless-auth::sql::challenge`

# module `passwordless-auth::sql::challenge`

- Kind: module
- Code: [`crates/passwordless-auth/src/sql/challenge.rs`](../../../../../crates/passwordless-auth/src/sql/challenge.rs)

## What it does

> Statements for the challenge life cycle and the signed-in session.

## Entry points and pages

None.

## Uses

- [module `passwordless-auth::sql::sends`](sends.md) · approximate · `use` line · [`crates/passwordless-auth/src/sql/challenge.rs:3`](../../../../../crates/passwordless-auth/src/sql/challenge.rs#L3)

Indirect: 2 more parts, through the parts above.

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__passwordless_auth__sql__challenge["module challenge"]:::this
  crate__passwordless_auth__sql__sends["module sends"]
  crate__passwordless_auth__sql__challenge -.-> crate__passwordless_auth__sql__sends
  classDef this stroke-width:3px
```
