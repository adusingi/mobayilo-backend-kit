---
type: Part
title: "module agent-surface::views::openapi"
description: "The OpenAPI 3.1 document of the REST routes, generated from the registry."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::views`](../views.md) › module `agent-surface::views::openapi`

# module `agent-surface::views::openapi`

- Kind: module
- Code: [`crates/agent-surface/src/views/openapi.rs`](../../../../../crates/agent-surface/src/views/openapi.rs)

## What it does

> The OpenAPI 3.1 document of the REST routes, generated from the registry.

## Entry points and pages

None.

## Uses

- [module `agent-surface::binding`](../binding.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/views/openapi.rs:8`](../../../../../crates/agent-surface/src/views/openapi.rs#L8)
- [module `agent-surface::error`](../error.md) · approximate · `use` line · [`crates/agent-surface/src/views/openapi.rs:9`](../../../../../crates/agent-surface/src/views/openapi.rs#L9)
- [module `agent-surface::registry`](../registry.md) · approximate · `use` line · [`crates/agent-surface/src/views/openapi.rs:10`](../../../../../crates/agent-surface/src/views/openapi.rs#L10)
- [module `agent-surface::schema`](../schema.md) · approximate · `use` line · [`crates/agent-surface/src/views/openapi.rs:11`](../../../../../crates/agent-surface/src/views/openapi.rs#L11)
- [module `agent-surface::tool`](../tool.md) · approximate · `use` line · [`crates/agent-surface/src/views/openapi.rs:12`](../../../../../crates/agent-surface/src/views/openapi.rs#L12)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__binding["module binding"]:::outside
  crate__agent_surface__error["module error"]:::outside
  crate__agent_surface__registry["module registry"]:::outside
  crate__agent_surface__schema["module schema"]:::outside
  crate__agent_surface__tool["module tool"]:::outside
  crate__agent_surface__views__openapi["module openapi"]:::this
  crate__agent_surface__views__openapi -.-> crate__agent_surface__binding
  crate__agent_surface__views__openapi -.-> crate__agent_surface__error
  crate__agent_surface__views__openapi -.-> crate__agent_surface__registry
  crate__agent_surface__views__openapi -.-> crate__agent_surface__schema
  crate__agent_surface__views__openapi -.-> crate__agent_surface__tool
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
