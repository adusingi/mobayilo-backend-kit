---
type: Part
title: "module worker-host::d1::statement::auth"
description: "No description yet."
x-ikarita-format: "1"
---

[Map](../../../../README.md) › [crate `worker-host`](../../../worker-host.md) › [module `worker-host::d1`](../../d1.md) › [module `worker-host::d1::statement`](../statement.md) › module `worker-host::d1::statement::auth`

# module `worker-host::d1::statement::auth`

- Kind: module
- Code: [`crates/worker-host/src/d1/statement.rs:102`](../../../../../../crates/worker-host/src/d1/statement.rs#L102)

## What it does

No description yet.

## Entry points and pages

None.

## Uses

- [crate `passwordless-auth`](../../../passwordless-auth.md) · approximate · 1 relation of a part inside · [`crates/worker-host/src/d1/statement.rs:104`](../../../../../../crates/worker-host/src/d1/statement.rs#L104)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__passwordless_auth("crate passwordless-auth · library"):::outside
  crate__worker_host__d1__statement__auth["module auth"]:::this
  crate__worker_host__d1__statement__auth -.-> crate__passwordless_auth
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
