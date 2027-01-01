---
type: Part
title: "module worker-host::limits"
description: "Counts the levels of `rate-limit` with the rate-limit bindings."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `worker-host`](../worker-host.md) › module `worker-host::limits`

# module `worker-host::limits`

- Kind: module
- Code: [`crates/worker-host/src/limits.rs`](../../../../crates/worker-host/src/limits.rs)

## What it does

> Counts the levels of `rate-limit` with the rate-limit bindings.

## Entry points and pages

None.

## Uses

- [crate `rate-limit`](../rate-limit.md) · approximate · `use` line, path in the code · [`crates/worker-host/src/limits.rs:3`](../../../../crates/worker-host/src/limits.rs#L3)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__rate_limit("crate rate-limit · library"):::outside
  crate__worker_host__limits["module limits"]:::this
  crate__worker_host__limits -.-> crate__rate_limit
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
