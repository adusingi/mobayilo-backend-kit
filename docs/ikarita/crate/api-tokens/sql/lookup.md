---
type: Part
title: "module api-tokens::sql::lookup"
description: "Statements for a request with a token: find it, then touch \"last used\"."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `api-tokens`](../../api-tokens.md) › [module `api-tokens::sql`](../sql.md) › module `api-tokens::sql::lookup`

# module `api-tokens::sql::lookup`

- Kind: module
- Code: [`crates/api-tokens/src/sql/lookup.rs`](../../../../../crates/api-tokens/src/sql/lookup.rs)

## What it does

> Statements for a request with a token: find it, then touch "last used".

## Entry points and pages

None.

## Uses

- [module `api-tokens::check`](../check.md) · approximate · `use` line, path in the code · [`crates/api-tokens/src/sql/lookup.rs:5`](../../../../../crates/api-tokens/src/sql/lookup.rs#L5)
- [module `api-tokens::digest`](../digest.md) · approximate · `use` line · [`crates/api-tokens/src/sql/lookup.rs:4`](../../../../../crates/api-tokens/src/sql/lookup.rs#L4)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__api_tokens__check["module check"]:::outside
  crate__api_tokens__digest["module digest"]:::outside
  crate__api_tokens__sql__lookup["module lookup"]:::this
  crate__api_tokens__sql__lookup -.-> crate__api_tokens__check
  crate__api_tokens__sql__lookup -.-> crate__api_tokens__digest
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
