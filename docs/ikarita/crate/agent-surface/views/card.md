---
type: Part
title: "module agent-surface::views::card"
description: "The A2A agent card, A2A 1.0 (`a2a.proto`, JSON field names in lowerCamelCase)."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::views`](../views.md) › module `agent-surface::views::card`

# module `agent-surface::views::card`

- Kind: module
- Code: [`crates/agent-surface/src/views/card.rs`](../../../../../crates/agent-surface/src/views/card.rs)

## What it does

> The A2A agent card, A2A 1.0 (`a2a.proto`, JSON field names in
> lowerCamelCase).
>
> Skills are the registry tools. The service speaks REST, UTCP and MCP,
> not the A2A message protocol, so `supportedInterfaces` is empty (it may
> list only real A2A endpoints) and the other interfaces are optional card
> extensions, the hook that A2A gives for this. Token skills name the
> bearer scheme in their `securityRequirements`; public skills need nothing.

## Entry points and pages

None.

## Uses

- [module `agent-surface::binding`](../binding.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/views/card.rs:12`](../../../../../crates/agent-surface/src/views/card.rs#L12)
- [module `agent-surface::mcp`](../mcp.md) · approximate · `use` line · [`crates/agent-surface/src/views/card.rs:13`](../../../../../crates/agent-surface/src/views/card.rs#L13)
- [module `agent-surface::registry`](../registry.md) · approximate · `use` line · [`crates/agent-surface/src/views/card.rs:14`](../../../../../crates/agent-surface/src/views/card.rs#L14)
- [module `agent-surface::tool`](../tool.md) · approximate · `use` line · [`crates/agent-surface/src/views/card.rs:15`](../../../../../crates/agent-surface/src/views/card.rs#L15)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__binding["module binding"]:::outside
  crate__agent_surface__mcp["module mcp"]:::outside
  crate__agent_surface__registry["module registry"]:::outside
  crate__agent_surface__tool["module tool"]:::outside
  crate__agent_surface__views__card["module card"]:::this
  crate__agent_surface__views__card -.-> crate__agent_surface__binding
  crate__agent_surface__views__card -.-> crate__agent_surface__mcp
  crate__agent_surface__views__card -.-> crate__agent_surface__registry
  crate__agent_surface__views__card -.-> crate__agent_surface__tool
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
