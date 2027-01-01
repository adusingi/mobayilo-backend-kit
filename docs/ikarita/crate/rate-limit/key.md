---
type: Part
title: "module rate-limit::key"
description: "The keys that a counter receives: the client of a request, from the address that the host trusts, and a token that the host found; and the network of the client, for a limit of a whole network."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `rate-limit`](../rate-limit.md) › module `rate-limit::key`

# module `rate-limit::key`

- Kind: module
- Code: [`crates/rate-limit/src/key.rs`](../../../../crates/rate-limit/src/key.rs)

## What it does

> The keys that a counter receives: the client of a request, from the
> address that the host trusts, and a token that the host found; and the
> network of the client, for a limit of a whole network.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `rate-limit::admit`](admit.md) · approximate · `use` line, path in the code · [`crates/rate-limit/src/admit.rs:4`](../../../../crates/rate-limit/src/admit.rs#L4)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__rate_limit__admit["module admit"]
  crate__rate_limit__key["module key"]:::this
  crate__rate_limit__admit -.-> crate__rate_limit__key
  classDef this stroke-width:3px
```
