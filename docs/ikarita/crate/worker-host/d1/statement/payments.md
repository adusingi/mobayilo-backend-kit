---
type: Part
title: "module worker-host::d1::statement::payments"
description: "`topup-payments` and `subscription-payments` share this type."
x-ikarita-format: "1"
---

[Map](../../../../README.md) › [crate `worker-host`](../../../worker-host.md) › [module `worker-host::d1`](../../d1.md) › [module `worker-host::d1::statement`](../statement.md) › module `worker-host::d1::statement::payments`

# module `worker-host::d1::statement::payments`

- Kind: module
- Code: [`crates/worker-host/src/d1/statement.rs:115`](../../../../../../crates/worker-host/src/d1/statement.rs#L115)

## What it does

> `topup-payments` and `subscription-payments` share this type.

## Entry points and pages

None.

## Uses

- [crate `stripe-protocol`](../../../stripe-protocol.md) · approximate · 1 relation of a part inside · [`crates/worker-host/src/d1/statement.rs:117`](../../../../../../crates/worker-host/src/d1/statement.rs#L117)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__stripe_protocol("crate stripe-protocol · library"):::outside
  crate__worker_host__d1__statement__payments["module payments"]:::this
  crate__worker_host__d1__statement__payments -.-> crate__stripe_protocol
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
