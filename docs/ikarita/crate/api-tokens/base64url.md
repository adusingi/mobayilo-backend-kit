---
type: Part
title: "module api-tokens::base64url"
description: "The base64url alphabet of RFC 4648, section 5, without padding."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `api-tokens`](../api-tokens.md) › module `api-tokens::base64url`

# module `api-tokens::base64url`

- Kind: module
- Code: [`crates/api-tokens/src/base64url.rs`](../../../../crates/api-tokens/src/base64url.rs)

## What it does

> The base64url alphabet of RFC 4648, section 5, without padding.
>
> The secret is 24 bytes: 8 groups of 3 bytes, so 32 characters and no
> padding. Every string of 32 characters of the alphabet decodes to
> exactly one 24-byte value, so a shape check is also a canonical check.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `api-tokens::format`](format.md) · approximate · `use` line, path in the code · [`crates/api-tokens/src/format.rs:4`](../../../../crates/api-tokens/src/format.rs#L4)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__api_tokens__base64url["module base64url"]:::this
  crate__api_tokens__format["module format"]
  crate__api_tokens__format -.-> crate__api_tokens__base64url
  classDef this stroke-width:3px
```
