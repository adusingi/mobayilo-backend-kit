---
type: Part
title: "module api-tokens::sql::manage"
description: "Statements for the owner of tokens: list and revoke."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `api-tokens`](../../api-tokens.md) › [module `api-tokens::sql`](../sql.md) › module `api-tokens::sql::manage`

# module `api-tokens::sql::manage`

- Kind: module
- Code: [`crates/api-tokens/src/sql/manage.rs`](../../../../../crates/api-tokens/src/sql/manage.rs)

## What it does

> Statements for the owner of tokens: list and revoke.

## Entry points and pages

None.

## Uses

- [module `api-tokens::check`](../check.md) · approximate · `use` line · [`crates/api-tokens/src/sql/manage.rs:4`](../../../../../crates/api-tokens/src/sql/manage.rs#L4)

## Used by

- [module `api-tokens::sql::create`](create.md) · approximate · `use` line · [`crates/api-tokens/src/sql/create.rs:4`](../../../../../crates/api-tokens/src/sql/create.rs#L4)

## Neighbours

```mermaid
flowchart TB
  crate__api_tokens__check["module check"]:::outside
  crate__api_tokens__sql__create["module create"]
  crate__api_tokens__sql__manage["module manage"]:::this
  crate__api_tokens__sql__create -.-> crate__api_tokens__sql__manage
  crate__api_tokens__sql__manage -.-> crate__api_tokens__check
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
