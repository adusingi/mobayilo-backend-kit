---
type: Part
title: "module api-tokens::check"
description: "Checks of the text and numbers that the host binds."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `api-tokens`](../api-tokens.md) › module `api-tokens::check`

# module `api-tokens::check`

- Kind: module
- Code: [`crates/api-tokens/src/check.rs`](../../../../crates/api-tokens/src/check.rs)

## What it does

> Checks of the text and numbers that the host binds. Each check refuses
> instead of changing the value, and no error carries the value.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `api-tokens::permissions`](permissions.md) · approximate · `use` line, path in the code · [`crates/api-tokens/src/permissions.rs:4`](../../../../crates/api-tokens/src/permissions.rs#L4)
- [module `api-tokens::sql`](sql.md) · approximate · 4 relations of parts inside · [`crates/api-tokens/src/sql/create.rs:8`](../../../../crates/api-tokens/src/sql/create.rs#L8)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__api_tokens__check["module check"]:::this
  crate__api_tokens__permissions["module permissions"]
  crate__api_tokens__sql["module sql"]
  crate__api_tokens__permissions -.-> crate__api_tokens__check
  crate__api_tokens__sql -.-> crate__api_tokens__check
  classDef this stroke-width:3px
```
