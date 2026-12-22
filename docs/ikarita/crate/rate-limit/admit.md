---
type: Part
title: "module rate-limit::admit"
description: "The order of the checks of one request, the counter port and the outcomes."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `rate-limit`](../rate-limit.md) › module `rate-limit::admit`

# module `rate-limit::admit`

- Kind: module
- Code: [`crates/rate-limit/src/admit.rs`](../../../../crates/rate-limit/src/admit.rs)

## What it does

> The order of the checks of one request, the counter port and the
> outcomes.

## Entry points and pages

None.

## Uses

- [module `rate-limit::key`](key.md) · approximate · `use` line, path in the code · [`crates/rate-limit/src/admit.rs:4`](../../../../crates/rate-limit/src/admit.rs#L4)
- [module `rate-limit::level`](level.md) · approximate · `use` line, path in the code · [`crates/rate-limit/src/admit.rs:5`](../../../../crates/rate-limit/src/admit.rs#L5)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__rate_limit__admit["module admit"]:::this
  crate__rate_limit__key["module key"]
  crate__rate_limit__level["module level"]
  crate__rate_limit__admit -.-> crate__rate_limit__key
  crate__rate_limit__admit -.-> crate__rate_limit__level
  classDef this stroke-width:3px
```
