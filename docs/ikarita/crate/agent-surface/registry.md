---
type: Part
title: "module agent-surface::registry"
description: "The `Registry`: the tools of a product and the `Service` that they belong to."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-surface`](../agent-surface.md) › module `agent-surface::registry`

# module `agent-surface::registry`

- Kind: module
- Code: [`crates/agent-surface/src/registry.rs`](../../../../crates/agent-surface/src/registry.rs)

## What it does

> The [`Registry`]: the tools of a product and the [`Service`] that they
> belong to. Every view and every dispatcher reads only this value.

## Entry points and pages

None.

## Uses

- [module `agent-surface::tool`](tool.md) · approximate · `use` line · [`crates/agent-surface/src/registry.rs:6`](../../../../crates/agent-surface/src/registry.rs#L6)

Indirect: 4 more parts, through the parts above.

## Used by

- [module `agent-surface::mcp`](mcp.md) · approximate · `use` line, and 2 relations of parts inside · [`crates/agent-surface/src/mcp/mod.rs:44`](../../../../crates/agent-surface/src/mcp/mod.rs#L44)
- [module `agent-surface::rest`](rest.md) · approximate · `use` line · [`crates/agent-surface/src/rest/mod.rs:24`](../../../../crates/agent-surface/src/rest/mod.rs#L24)
- [module `agent-surface::serve`](serve.md) · approximate · `use` line · [`crates/agent-surface/src/serve.rs:6`](../../../../crates/agent-surface/src/serve.rs#L6)
- [module `agent-surface::testkit`](testkit.md) · approximate · `use` line, and 2 relations of parts inside · [`crates/agent-surface/src/testkit/mod.rs:20`](../../../../crates/agent-surface/src/testkit/mod.rs#L20)
- [module `agent-surface::views`](views.md) · approximate · `use` line, and 4 relations of parts inside · [`crates/agent-surface/src/views/mod.rs:16`](../../../../crates/agent-surface/src/views/mod.rs#L16)

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__mcp["module mcp"]
  crate__agent_surface__registry["module registry"]:::this
  crate__agent_surface__rest["module rest"]
  crate__agent_surface__serve["module serve"]
  crate__agent_surface__testkit["module testkit"]
  crate__agent_surface__tool["module tool"]
  crate__agent_surface__views["module views"]
  crate__agent_surface__mcp -.-> crate__agent_surface__registry
  crate__agent_surface__registry -.-> crate__agent_surface__tool
  crate__agent_surface__rest -.-> crate__agent_surface__registry
  crate__agent_surface__serve -.-> crate__agent_surface__registry
  crate__agent_surface__testkit -.-> crate__agent_surface__registry
  crate__agent_surface__views -.-> crate__agent_surface__registry
  classDef this stroke-width:3px
```
