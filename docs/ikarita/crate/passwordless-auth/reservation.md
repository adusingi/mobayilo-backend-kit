---
type: Part
title: "module passwordless-auth::reservation"
description: "A reserved attempt: the only input from which a proof is compared."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `passwordless-auth`](../passwordless-auth.md) › module `passwordless-auth::reservation`

# module `passwordless-auth::reservation`

- Kind: module
- Code: [`crates/passwordless-auth/src/reservation.rs`](../../../../crates/passwordless-auth/src/reservation.rs)

## What it does

> A reserved attempt: the only input from which a proof is compared.

## Entry points and pages

None.

## Uses

- [module `passwordless-auth::issue`](issue.md) · approximate · `use` line · [`crates/passwordless-auth/src/reservation.rs:4`](../../../../crates/passwordless-auth/src/reservation.rs#L4)
- [module `passwordless-auth::random`](random.md) · approximate · `use` line · [`crates/passwordless-auth/src/reservation.rs:5`](../../../../crates/passwordless-auth/src/reservation.rs#L5)

Indirect: 1 more part, through the parts above.

## Used by

- [module `passwordless-auth::evaluate`](evaluate.md) · approximate · `use` line, path in the code · [`crates/passwordless-auth/src/evaluate.rs:5`](../../../../crates/passwordless-auth/src/evaluate.rs#L5)
- [module `passwordless-auth::sql`](sql.md) · approximate · 1 relation of a part inside · [`crates/passwordless-auth/src/sql/reserve.rs:6`](../../../../crates/passwordless-auth/src/sql/reserve.rs#L6)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__passwordless_auth__evaluate["module evaluate"]
  crate__passwordless_auth__issue["module issue"]
  crate__passwordless_auth__random["module random"]
  crate__passwordless_auth__reservation["module reservation"]:::this
  crate__passwordless_auth__sql["module sql"]
  crate__passwordless_auth__evaluate -.-> crate__passwordless_auth__reservation
  crate__passwordless_auth__reservation -.-> crate__passwordless_auth__issue
  crate__passwordless_auth__reservation -.-> crate__passwordless_auth__random
  crate__passwordless_auth__sql -.-> crate__passwordless_auth__reservation
  classDef this stroke-width:3px
```
