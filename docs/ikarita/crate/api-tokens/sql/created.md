---
type: Part
title: "module api-tokens::sql::created"
description: "The statements of one create and the reader of their results (review 20, L1 and M3)."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `api-tokens`](../../api-tokens.md) › [module `api-tokens::sql`](../sql.md) › module `api-tokens::sql::created`

# module `api-tokens::sql::created`

- Kind: module
- Code: [`crates/api-tokens/src/sql/created.rs`](../../../../../crates/api-tokens/src/sql/created.rs)

## What it does

> The statements of one create and the reader of their results
> (review 20, L1 and M3).

## Entry points and pages

None.

## Uses

- [module `api-tokens::check`](../check.md) · approximate · `use` line, path in the code · [`crates/api-tokens/src/sql/created.rs:6`](../../../../../crates/api-tokens/src/sql/created.rs#L6)

## Used by

- [module `api-tokens::sql::create`](create.md) · approximate · `use` line · [`crates/api-tokens/src/sql/create.rs:4`](../../../../../crates/api-tokens/src/sql/create.rs#L4)

## Neighbours

```mermaid
flowchart TB
  crate__api_tokens__check["module check"]:::outside
  crate__api_tokens__sql__create["module create"]
  crate__api_tokens__sql__created["module created"]:::this
  crate__api_tokens__sql__create -.-> crate__api_tokens__sql__created
  crate__api_tokens__sql__created -.-> crate__api_tokens__check
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
