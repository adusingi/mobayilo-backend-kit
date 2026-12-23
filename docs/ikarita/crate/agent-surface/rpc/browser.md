---
type: Part
title: "module agent-surface::rpc::browser"
description: "The browser side of a JSON-RPC endpoint: the origin rule against DNS rebinding, the CORS headers of an answer and the CORS preflight."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::rpc`](../rpc.md) › module `agent-surface::rpc::browser`

# module `agent-surface::rpc::browser`

- Kind: module
- Code: [`crates/agent-surface/src/rpc/browser.rs`](../../../../../crates/agent-surface/src/rpc/browser.rs)

## What it does

> The browser side of a JSON-RPC endpoint: the origin rule against DNS
> rebinding, the CORS headers of an answer and the CORS preflight.
>
> A browser `Origin` must be the own origin ([`Request::origin`]), a
> loopback origin or in the allowlist of the host, else 403. This defence
> holds only when `Request::origin` is the configured public origin of the
> service: an origin built from the `Host` header is the attacker's own
> origin in a rebinding attack.

## Entry points and pages

None.

## Uses

- [module `agent-surface::http`](../http.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/rpc/browser.rs:11`](../../../../../crates/agent-surface/src/rpc/browser.rs#L11)
- [module `agent-surface::text`](../text.md) · approximate · `use` line · [`crates/agent-surface/src/rpc/browser.rs:12`](../../../../../crates/agent-surface/src/rpc/browser.rs#L12)

## Used by

- [module `agent-surface::a2a`](../a2a.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/a2a/mod.rs:41`](../../../../../crates/agent-surface/src/a2a/mod.rs#L41)
- [module `agent-surface::mcp`](../mcp.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/mcp/mod.rs:42`](../../../../../crates/agent-surface/src/mcp/mod.rs#L42)

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__a2a["module a2a"]:::outside
  crate__agent_surface__http["module http"]:::outside
  crate__agent_surface__mcp["module mcp"]:::outside
  crate__agent_surface__rpc__browser["module browser"]:::this
  crate__agent_surface__text["module text"]:::outside
  crate__agent_surface__a2a -.-> crate__agent_surface__rpc__browser
  crate__agent_surface__mcp -.-> crate__agent_surface__rpc__browser
  crate__agent_surface__rpc__browser -.-> crate__agent_surface__http
  crate__agent_surface__rpc__browser -.-> crate__agent_surface__text
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
