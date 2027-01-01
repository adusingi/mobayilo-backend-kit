---
type: Part
title: "module api-tokens::digest"
description: "The stored form of a token: the SHA-256 digest of its full text."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `api-tokens`](../api-tokens.md) › module `api-tokens::digest`

# module `api-tokens::digest`

- Kind: module
- Code: [`crates/api-tokens/src/digest.rs`](../../../../crates/api-tokens/src/digest.rs)

## What it does

> The stored form of a token: the SHA-256 digest of its full text.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `api-tokens::format`](format.md) · approximate · `use` line · [`crates/api-tokens/src/format.rs:3`](../../../../crates/api-tokens/src/format.rs#L3)
- [module `api-tokens::header`](header.md) · approximate · `use` line · [`crates/api-tokens/src/header.rs:4`](../../../../crates/api-tokens/src/header.rs#L4)
- [module `api-tokens::sql`](sql.md) · approximate · 2 relations of parts inside · [`crates/api-tokens/src/sql/create.rs:6`](../../../../crates/api-tokens/src/sql/create.rs#L6)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__api_tokens__digest["module digest"]:::this
  crate__api_tokens__format["module format"]
  crate__api_tokens__header["module header"]
  crate__api_tokens__sql["module sql"]
  crate__api_tokens__format -.-> crate__api_tokens__digest
  crate__api_tokens__header -.-> crate__api_tokens__digest
  crate__api_tokens__sql -.-> crate__api_tokens__digest
  classDef this stroke-width:3px
```
