---
type: Part
title: "module passwordless-auth::sql::reserve"
description: "The reservation statements: count one attempt before any comparison."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `passwordless-auth`](../../passwordless-auth.md) › [module `passwordless-auth::sql`](../sql.md) › module `passwordless-auth::sql::reserve`

# module `passwordless-auth::sql::reserve`

- Kind: module
- Code: [`crates/passwordless-auth/src/sql/reserve.rs`](../../../../../crates/passwordless-auth/src/sql/reserve.rs)

## What it does

> The reservation statements: count one attempt before any comparison.

## Entry points and pages

None.

## Uses

- [module `passwordless-auth::issue`](../issue.md) · approximate · path in the code · [`crates/passwordless-auth/src/sql/reserve.rs:84`](../../../../../crates/passwordless-auth/src/sql/reserve.rs#L84)
- [module `passwordless-auth::random`](../random.md) · approximate · `use` line · [`crates/passwordless-auth/src/sql/reserve.rs:5`](../../../../../crates/passwordless-auth/src/sql/reserve.rs#L5)
- [module `passwordless-auth::reservation`](../reservation.md) · approximate · `use` line, path in the code · [`crates/passwordless-auth/src/sql/reserve.rs:6`](../../../../../crates/passwordless-auth/src/sql/reserve.rs#L6)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__passwordless_auth__issue["module issue"]:::outside
  crate__passwordless_auth__random["module random"]:::outside
  crate__passwordless_auth__reservation["module reservation"]:::outside
  crate__passwordless_auth__sql__reserve["module reserve"]:::this
  crate__passwordless_auth__sql__reserve -.-> crate__passwordless_auth__issue
  crate__passwordless_auth__sql__reserve -.-> crate__passwordless_auth__random
  crate__passwordless_auth__sql__reserve -.-> crate__passwordless_auth__reservation
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
