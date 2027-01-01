---
type: Part
title: "module worker-host::mail"
description: "Sends one email that `mail-delivery` prepared, with the `fetch` of the Worker."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `worker-host`](../worker-host.md) › module `worker-host::mail`

# module `worker-host::mail`

- Kind: module
- Code: [`crates/worker-host/src/mail.rs`](../../../../crates/worker-host/src/mail.rs)

## What it does

> Sends one email that `mail-delivery` prepared, with the `fetch` of the
> Worker.

## Entry points and pages

None.

## Uses

- [crate `mail-delivery`](../mail-delivery.md) · approximate · `use` line, path in the code · [`crates/worker-host/src/mail.rs:5`](../../../../crates/worker-host/src/mail.rs#L5)
- [module `worker-host::body`](body.md) · approximate · `use` line, path in the code · [`crates/worker-host/src/mail.rs:4`](../../../../crates/worker-host/src/mail.rs#L4)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__mail_delivery("crate mail-delivery · library"):::outside
  crate__worker_host__body["module body"]
  crate__worker_host__mail["module mail"]:::this
  crate__worker_host__mail -.-> crate__mail_delivery
  crate__worker_host__mail -.-> crate__worker_host__body
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
