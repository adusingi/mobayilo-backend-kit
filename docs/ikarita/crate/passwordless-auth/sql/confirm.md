---
type: Part
title: "module passwordless-auth::sql::confirm"
description: "The confirm step of a link: a one-time nonce binds the `POST` to the `GET` of the same browser (review 08, finding A1)."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `passwordless-auth`](../../passwordless-auth.md) › [module `passwordless-auth::sql`](../sql.md) › module `passwordless-auth::sql::confirm`

# module `passwordless-auth::sql::confirm`

- Kind: module
- Code: [`crates/passwordless-auth/src/sql/confirm.rs`](../../../../../crates/passwordless-auth/src/sql/confirm.rs)

## What it does

> The confirm step of a link: a one-time nonce binds the `POST` to the
> `GET` of the same browser (review 08, finding A1). The crate reads the
> query string, the form body and the `Cookie` header itself, and each
> step checks its method (review 10, finding L3).

## Entry points and pages

None.

## Uses

- [module `passwordless-auth::issue`](../issue.md) · approximate · path in the code · [`crates/passwordless-auth/src/sql/confirm.rs:112`](../../../../../crates/passwordless-auth/src/sql/confirm.rs#L112)
- [module `passwordless-auth::random`](../random.md) · approximate · `use` line · [`crates/passwordless-auth/src/sql/confirm.rs:7`](../../../../../crates/passwordless-auth/src/sql/confirm.rs#L7)
- [module `passwordless-auth::request`](../request.md) · approximate · `use` line · [`crates/passwordless-auth/src/sql/confirm.rs:8`](../../../../../crates/passwordless-auth/src/sql/confirm.rs#L8)
- [module `passwordless-auth::web`](../web.md) · approximate · `use` line · [`crates/passwordless-auth/src/sql/confirm.rs:10`](../../../../../crates/passwordless-auth/src/sql/confirm.rs#L10)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__passwordless_auth__issue["module issue"]:::outside
  crate__passwordless_auth__random["module random"]:::outside
  crate__passwordless_auth__request["module request"]:::outside
  crate__passwordless_auth__sql__confirm["module confirm"]:::this
  crate__passwordless_auth__web["module web"]:::outside
  crate__passwordless_auth__sql__confirm -.-> crate__passwordless_auth__issue
  crate__passwordless_auth__sql__confirm -.-> crate__passwordless_auth__random
  crate__passwordless_auth__sql__confirm -.-> crate__passwordless_auth__request
  crate__passwordless_auth__sql__confirm -.-> crate__passwordless_auth__web
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
