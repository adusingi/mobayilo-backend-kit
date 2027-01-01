---
type: Part
title: "module worker-host::body"
description: "Reads a body without trust in its `Content-Length`."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `worker-host`](../worker-host.md) › module `worker-host::body`

# module `worker-host::body`

- Kind: module
- Code: [`crates/worker-host/src/body.rs`](../../../../crates/worker-host/src/body.rs)

## What it does

> Reads a body without trust in its `Content-Length`.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `worker-host::mail`](mail.md) · approximate · `use` line, path in the code · [`crates/worker-host/src/mail.rs:4`](../../../../crates/worker-host/src/mail.rs#L4)
- [module `worker-host::surface`](surface.md) · approximate · `use` line, path in the code · [`crates/worker-host/src/surface.rs:3`](../../../../crates/worker-host/src/surface.rs#L3)

## Neighbours

```mermaid
flowchart TB
  crate__worker_host__body["module body"]:::this
  crate__worker_host__mail["module mail"]
  crate__worker_host__surface["module surface"]
  crate__worker_host__mail -.-> crate__worker_host__body
  crate__worker_host__surface -.-> crate__worker_host__body
  classDef this stroke-width:3px
```
