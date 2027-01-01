---
type: Part
title: "module rate-limit::level"
description: "A level: one limit for one kind of caller, and what a counter failure means at that level."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `rate-limit`](../rate-limit.md) › module `rate-limit::level`

# module `rate-limit::level`

- Kind: module
- Code: [`crates/rate-limit/src/level.rs`](../../../../crates/rate-limit/src/level.rs)

## What it does

> A level: one limit for one kind of caller, and what a counter failure
> means at that level.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `rate-limit::admit`](admit.md) · approximate · `use` line, path in the code · [`crates/rate-limit/src/admit.rs:5`](../../../../crates/rate-limit/src/admit.rs#L5)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__rate_limit__admit["module admit"]
  crate__rate_limit__level["module level"]:::this
  crate__rate_limit__admit -.-> crate__rate_limit__level
  classDef this stroke-width:3px
```
