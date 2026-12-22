---
type: Part
title: "module api-tokens::sql::create"
description: "Statements that insert a token: create (with a limit or a guarded replace) and import."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `api-tokens`](../../api-tokens.md) › [module `api-tokens::sql`](../sql.md) › module `api-tokens::sql::create`

# module `api-tokens::sql::create`

- Kind: module
- Code: [`crates/api-tokens/src/sql/create.rs`](../../../../../crates/api-tokens/src/sql/create.rs)

## What it does

> Statements that insert a token: create (with a limit or a guarded
> replace) and import.

## Entry points and pages

None.

## Uses

- [module `api-tokens::check`](../check.md) · approximate · `use` line, path in the code · [`crates/api-tokens/src/sql/create.rs:8`](../../../../../crates/api-tokens/src/sql/create.rs#L8)
- [module `api-tokens::digest`](../digest.md) · approximate · `use` line · [`crates/api-tokens/src/sql/create.rs:6`](../../../../../crates/api-tokens/src/sql/create.rs#L6)
- [module `api-tokens::format`](../format.md) · approximate · `use` line · [`crates/api-tokens/src/sql/create.rs:7`](../../../../../crates/api-tokens/src/sql/create.rs#L7)
- [module `api-tokens::sql::created`](created.md) · approximate · `use` line · [`crates/api-tokens/src/sql/create.rs:4`](../../../../../crates/api-tokens/src/sql/create.rs#L4)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__api_tokens__check["module check"]:::outside
  crate__api_tokens__digest["module digest"]:::outside
  crate__api_tokens__format["module format"]:::outside
  crate__api_tokens__sql__create["module create"]:::this
  crate__api_tokens__sql__created["module created"]
  crate__api_tokens__sql__create -.-> crate__api_tokens__check
  crate__api_tokens__sql__create -.-> crate__api_tokens__digest
  crate__api_tokens__sql__create -.-> crate__api_tokens__format
  crate__api_tokens__sql__create -.-> crate__api_tokens__sql__created
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
