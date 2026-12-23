---
type: Part
title: "module agent-surface::rpc::refusal"
description: "The JSON-RPC answers that come before any method runs: a body that is too large (413), a rate limit of the host (429 with `Retry-After`), and the host's refusal of the caller (401 with its challenge, or 403)."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::rpc`](../rpc.md) › module `agent-surface::rpc::refusal`

# module `agent-surface::rpc::refusal`

- Kind: module
- Code: [`crates/agent-surface/src/rpc/refusal.rs`](../../../../../crates/agent-surface/src/rpc/refusal.rs)

## What it does

> The JSON-RPC answers that come before any method runs: a body that is
> too large (413), a rate limit of the host (429 with `Retry-After`), and
> the host's refusal of the caller (401 with its challenge, or 403).

## Entry points and pages

None.

## Uses

- [module `agent-surface::http`](../http.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/rpc/refusal.rs:8`](../../../../../crates/agent-surface/src/rpc/refusal.rs#L8)

## Used by

- [module `agent-surface::a2a`](../a2a.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/a2a/mod.rs:41`](../../../../../crates/agent-surface/src/a2a/mod.rs#L41)
- [module `agent-surface::mcp`](../mcp.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/mcp/mod.rs:42`](../../../../../crates/agent-surface/src/mcp/mod.rs#L42)

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__a2a["module a2a"]:::outside
  crate__agent_surface__http["module http"]:::outside
  crate__agent_surface__mcp["module mcp"]:::outside
  crate__agent_surface__rpc__refusal["module refusal"]:::this
  crate__agent_surface__a2a -.-> crate__agent_surface__rpc__refusal
  crate__agent_surface__mcp -.-> crate__agent_surface__rpc__refusal
  crate__agent_surface__rpc__refusal -.-> crate__agent_surface__http
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
