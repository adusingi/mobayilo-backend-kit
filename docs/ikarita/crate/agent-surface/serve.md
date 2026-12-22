---
type: Part
title: "module agent-surface::serve"
description: "The one entry point of a host: `Registry::handle` answers every path of the agent surface, and `Registry::target` says which tool a request calls, so that the host can decide about the caller first."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-surface`](../agent-surface.md) › module `agent-surface::serve`

# module `agent-surface::serve`

- Kind: module
- Code: [`crates/agent-surface/src/serve.rs`](../../../../crates/agent-surface/src/serve.rs)

## What it does

> The one entry point of a host: [`Registry::handle`] answers every path
> of the agent surface, and [`Registry::target`] says which tool a request
> calls, so that the host can decide about the caller first.

## Entry points and pages

None.

## Uses

- [module `agent-surface::http`](http.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/serve.rs:5`](../../../../crates/agent-surface/src/serve.rs#L5)
- [module `agent-surface::mcp`](mcp.md) · approximate · path in the code · [`crates/agent-surface/src/serve.rs:18`](../../../../crates/agent-surface/src/serve.rs#L18)
- [module `agent-surface::registry`](registry.md) · approximate · `use` line · [`crates/agent-surface/src/serve.rs:6`](../../../../crates/agent-surface/src/serve.rs#L6)
- [module `agent-surface::rest`](rest.md) · approximate · `use` line, path in the code, and 1 relation of a part inside · [`crates/agent-surface/src/serve.rs:7`](../../../../crates/agent-surface/src/serve.rs#L7)
- [module `agent-surface::tool`](tool.md) · approximate · `use` line · [`crates/agent-surface/src/serve.rs:8`](../../../../crates/agent-surface/src/serve.rs#L8)

Indirect: 5 more parts, through the parts above.

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__http["module http"]
  crate__agent_surface__mcp["module mcp"]
  crate__agent_surface__registry["module registry"]
  crate__agent_surface__rest["module rest"]
  crate__agent_surface__serve["module serve"]:::this
  crate__agent_surface__tool["module tool"]
  crate__agent_surface__serve -.-> crate__agent_surface__http
  crate__agent_surface__serve -.-> crate__agent_surface__mcp
  crate__agent_surface__serve -.-> crate__agent_surface__registry
  crate__agent_surface__serve -.-> crate__agent_surface__rest
  crate__agent_surface__serve -.-> crate__agent_surface__tool
  classDef this stroke-width:3px
```
