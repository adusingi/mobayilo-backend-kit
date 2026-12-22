---
type: Part
title: "module passwordless-auth::sql::sends"
description: "Statements for the send limits and for housekeeping."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `passwordless-auth`](../../passwordless-auth.md) › [module `passwordless-auth::sql`](../sql.md) › module `passwordless-auth::sql::sends`

# module `passwordless-auth::sql::sends`

- Kind: module
- Code: [`crates/passwordless-auth/src/sql/sends.rs`](../../../../../crates/passwordless-auth/src/sql/sends.rs)

## What it does

> Statements for the send limits and for housekeeping.

## Entry points and pages

None.

## Uses

- [module `passwordless-auth::issue`](../issue.md) · approximate · path in the code · [`crates/passwordless-auth/src/sql/sends.rs:109`](../../../../../crates/passwordless-auth/src/sql/sends.rs#L109)
- [module `passwordless-auth::limits`](../limits.md) · approximate · `use` line · [`crates/passwordless-auth/src/sql/sends.rs:4`](../../../../../crates/passwordless-auth/src/sql/sends.rs#L4)

## Used by

- [module `passwordless-auth::sql::challenge`](challenge.md) · approximate · `use` line · [`crates/passwordless-auth/src/sql/challenge.rs:3`](../../../../../crates/passwordless-auth/src/sql/challenge.rs#L3)

## Neighbours

```mermaid
flowchart TB
  crate__passwordless_auth__issue["module issue"]:::outside
  crate__passwordless_auth__limits["module limits"]:::outside
  crate__passwordless_auth__sql__challenge["module challenge"]
  crate__passwordless_auth__sql__sends["module sends"]:::this
  crate__passwordless_auth__sql__challenge -.-> crate__passwordless_auth__sql__sends
  crate__passwordless_auth__sql__sends -.-> crate__passwordless_auth__issue
  crate__passwordless_auth__sql__sends -.-> crate__passwordless_auth__limits
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
