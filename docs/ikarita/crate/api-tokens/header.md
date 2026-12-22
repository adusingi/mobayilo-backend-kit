---
type: Part
title: "module api-tokens::header"
description: "Reads the token of a request from `Authorization: Bearer` (RFC 6750, section 2.1) or `X-API-Key`."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `api-tokens`](../api-tokens.md) › module `api-tokens::header`

# module `api-tokens::header`

- Kind: module
- Code: [`crates/api-tokens/src/header.rs`](../../../../crates/api-tokens/src/header.rs)

## What it does

> Reads the token of a request from `Authorization: Bearer` (RFC 6750,
> section 2.1) or `X-API-Key`.

## Entry points and pages

None.

## Uses

- [module `api-tokens::digest`](digest.md) · approximate · `use` line · [`crates/api-tokens/src/header.rs:4`](../../../../crates/api-tokens/src/header.rs#L4)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__api_tokens__digest["module digest"]
  crate__api_tokens__header["module header"]:::this
  crate__api_tokens__header -.-> crate__api_tokens__digest
  classDef this stroke-width:3px
```
