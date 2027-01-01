---
type: Part
title: "module worker-host::surface"
description: "The requests and responses of `agent-surface` in a Worker."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `worker-host`](../worker-host.md) › module `worker-host::surface`

# module `worker-host::surface`

- Kind: module
- Code: [`crates/worker-host/src/surface.rs`](../../../../crates/worker-host/src/surface.rs)

## What it does

> The requests and responses of `agent-surface` in a Worker.

## Entry points and pages

None.

## Uses

- [crate `agent-surface`](../agent-surface.md) · approximate · `use` line, path in the code · [`crates/worker-host/src/surface.rs:4`](../../../../crates/worker-host/src/surface.rs#L4)
- [module `worker-host::body`](body.md) · approximate · `use` line, path in the code · [`crates/worker-host/src/surface.rs:3`](../../../../crates/worker-host/src/surface.rs#L3)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface("crate agent-surface · library"):::outside
  crate__worker_host__body["module body"]
  crate__worker_host__surface["module surface"]:::this
  crate__worker_host__surface -.-> crate__agent_surface
  crate__worker_host__surface -.-> crate__worker_host__body
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
