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
> Skills are the registry tools. `supportedInterfaces` lists the one A2A
> endpoint (JSON-RPC, 1.0). The other interfaces are optional card
> extensions, the hook that A2A gives for this, and so is `skill-call`: how
> a message names a skill and its input, which A2A 1.0 does not say, with
> the input schema of each skill. Token skills name the bearer scheme in
> their `securityRequirements`; public skills need nothing.

## Entry points and pages

None.

## Uses

- [module `agent-surface::a2a`](../a2a.md) · approximate · `use` line · [`crates/agent-surface/src/views/card.rs:13`](../../../../../crates/agent-surface/src/views/card.rs#L13)
- [module `agent-surface::binding`](../binding.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/views/card.rs:14`](../../../../../crates/agent-surface/src/views/card.rs#L14)
- [module `agent-surface::mcp`](../mcp.md) · approximate · `use` line · [`crates/agent-surface/src/views/card.rs:15`](../../../../../crates/agent-surface/src/views/card.rs#L15)
- [module `agent-surface::registry`](../registry.md) · approximate · `use` line · [`crates/agent-surface/src/views/card.rs:16`](../../../../../crates/agent-surface/src/views/card.rs#L16)
- [module `agent-surface::tool`](../tool.md) · approximate · `use` line · [`crates/agent-surface/src/views/card.rs:17`](../../../../../crates/agent-surface/src/views/card.rs#L17)

## Used by

- [module `agent-surface::views::llms`](llms.md) · approximate · `use` line · [`crates/agent-surface/src/views/llms.rs:19`](../../../../../crates/agent-surface/src/views/llms.rs#L19)

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__a2a["module a2a"]:::outside
  crate__agent_surface__binding["module binding"]:::outside
  crate__agent_surface__mcp["module mcp"]:::outside
  crate__agent_surface__registry["module registry"]:::outside
  crate__agent_surface__tool["module tool"]:::outside
  crate__agent_surface__views__card["module card"]:::this
  crate__agent_surface__views__llms["module llms"]
  crate__agent_surface__views__card -.-> crate__agent_surface__a2a
  crate__agent_surface__views__card -.-> crate__agent_surface__binding
  crate__agent_surface__views__card -.-> crate__agent_surface__mcp
  crate__agent_surface__views__card -.-> crate__agent_surface__registry
  crate__agent_surface__views__card -.-> crate__agent_surface__tool
  crate__agent_surface__views__llms -.-> crate__agent_surface__views__card
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
