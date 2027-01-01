---
type: Part
title: "module api-tokens::format"
description: "The token format: a host prefix and 32 base64url characters."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `api-tokens`](../api-tokens.md) › module `api-tokens::format`

# module `api-tokens::format`

- Kind: module
- Code: [`crates/api-tokens/src/format.rs`](../../../../crates/api-tokens/src/format.rs)

## What it does

> The token format: a host prefix and 32 base64url characters.

## Entry points and pages

None.

## Uses

- [module `api-tokens::base64url`](base64url.md) · approximate · `use` line, path in the code · [`crates/api-tokens/src/format.rs:4`](../../../../crates/api-tokens/src/format.rs#L4)
- [module `api-tokens::digest`](digest.md) · approximate · `use` line · [`crates/api-tokens/src/format.rs:3`](../../../../crates/api-tokens/src/format.rs#L3)

## Used by

- [module `api-tokens::sql`](sql.md) · approximate · 1 relation of a part inside · [`crates/api-tokens/src/sql/create.rs:7`](../../../../crates/api-tokens/src/sql/create.rs#L7)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__api_tokens__base64url["module base64url"]
  crate__api_tokens__digest["module digest"]
  crate__api_tokens__format["module format"]:::this
  crate__api_tokens__sql["module sql"]
  crate__api_tokens__format -.-> crate__api_tokens__base64url
  crate__api_tokens__format -.-> crate__api_tokens__digest
  crate__api_tokens__sql -.-> crate__api_tokens__format
  classDef this stroke-width:3px
```
