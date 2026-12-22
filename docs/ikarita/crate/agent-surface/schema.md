---
type: Part
title: "module agent-surface::schema"
description: "JSON Schema generation rules for every agent-facing schema."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-surface`](../agent-surface.md) › module `agent-surface::schema`

# module `agent-surface::schema`

- Kind: module
- Code: [`crates/agent-surface/src/schema.rs`](../../../../crates/agent-surface/src/schema.rs)

## What it does

> JSON Schema generation rules for every agent-facing schema.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `agent-surface::tool`](tool.md) · approximate · `use` line · [`crates/agent-surface/src/tool.rs:15`](../../../../crates/agent-surface/src/tool.rs#L15)
- [module `agent-surface::views`](views.md) · approximate · 2 relations of parts inside · [`crates/agent-surface/src/views/openapi.rs:11`](../../../../crates/agent-surface/src/views/openapi.rs#L11)

Indirect: 5 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__schema["module schema"]:::this
  crate__agent_surface__tool["module tool"]
  crate__agent_surface__views["module views"]
  crate__agent_surface__tool -.-> crate__agent_surface__schema
  crate__agent_surface__views -.-> crate__agent_surface__schema
  classDef this stroke-width:3px
```
