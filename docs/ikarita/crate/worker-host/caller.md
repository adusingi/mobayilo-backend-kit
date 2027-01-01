---
type: Part
title: "module worker-host::caller"
description: "Who sends a request: the rate limits, then the token, as the decision that `agent-surface` needs, and then what the token may do."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `worker-host`](../worker-host.md) › module `worker-host::caller`

# module `worker-host::caller`

- Kind: module
- Code: [`crates/worker-host/src/caller.rs`](../../../../crates/worker-host/src/caller.rs)

## What it does

> Who sends a request: the rate limits, then the token, as the decision
> that `agent-surface` needs, and then what the token may do.

## Entry points and pages

None.

## Uses

- [crate `agent-surface`](../agent-surface.md) · approximate · `use` line, path in the code · [`crates/worker-host/src/caller.rs:5`](../../../../crates/worker-host/src/caller.rs#L5)
- [crate `api-tokens`](../api-tokens.md) · approximate · `use` line, and 1 relation of a part inside · [`crates/worker-host/src/caller.rs:7`](../../../../crates/worker-host/src/caller.rs#L7)
- [crate `rate-limit`](../rate-limit.md) · approximate · `use` line, path in the code, and 1 relation of a part inside · [`crates/worker-host/src/caller.rs:8`](../../../../crates/worker-host/src/caller.rs#L8)
- [module `worker-host::d1`](d1.md) · approximate · `use` line, path in the code · [`crates/worker-host/src/caller.rs:4`](../../../../crates/worker-host/src/caller.rs#L4)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface("crate agent-surface · library"):::outside
  crate__api_tokens("crate api-tokens · library"):::outside
  crate__rate_limit("crate rate-limit · library"):::outside
  crate__worker_host__caller["module caller"]:::this
  crate__worker_host__d1["module d1"]
  crate__worker_host__caller -.-> crate__agent_surface
  crate__worker_host__caller -.-> crate__api_tokens
  crate__worker_host__caller -.-> crate__rate_limit
  crate__worker_host__caller -.-> crate__worker_host__d1
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
