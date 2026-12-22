---
type: Part
title: "module agent-surface::binding"
description: "The plain data of a tool besides its types: who may call it, what it does to the world, and how the REST API exposes it."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-surface`](../agent-surface.md) › module `agent-surface::binding`

# module `agent-surface::binding`

- Kind: module
- Code: [`crates/agent-surface/src/binding.rs`](../../../../crates/agent-surface/src/binding.rs)

## What it does

> The plain data of a tool besides its types: who may call it, what it does
> to the world, and how the REST API exposes it.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `agent-surface::mcp`](mcp.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/mcp/methods.rs:11`](../../../../crates/agent-surface/src/mcp/methods.rs#L11)
- [module `agent-surface::rest`](rest.md) · approximate · `use` line, path in the code, and 2 relations of parts inside · [`crates/agent-surface/src/rest/mod.rs:19`](../../../../crates/agent-surface/src/rest/mod.rs#L19)
- [module `agent-surface::testkit`](testkit.md) · approximate · 2 relations of parts inside · [`crates/agent-surface/src/testkit/outputs.rs:7`](../../../../crates/agent-surface/src/testkit/outputs.rs#L7)
- [module `agent-surface::tool`](tool.md) · approximate · `use` line · [`crates/agent-surface/src/tool.rs:13`](../../../../crates/agent-surface/src/tool.rs#L13)
- [module `agent-surface::views`](views.md) · approximate · `use` line, path in the code, and 4 relations of parts inside · [`crates/agent-surface/src/views/mod.rs:15`](../../../../crates/agent-surface/src/views/mod.rs#L15)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__binding["module binding"]:::this
  crate__agent_surface__mcp["module mcp"]
  crate__agent_surface__rest["module rest"]
  crate__agent_surface__testkit["module testkit"]
  crate__agent_surface__tool["module tool"]
  crate__agent_surface__views["module views"]
  crate__agent_surface__mcp -.-> crate__agent_surface__binding
  crate__agent_surface__rest -.-> crate__agent_surface__binding
  crate__agent_surface__testkit -.-> crate__agent_surface__binding
  crate__agent_surface__tool -.-> crate__agent_surface__binding
  crate__agent_surface__views -.-> crate__agent_surface__binding
  classDef this stroke-width:3px
```
