---
type: Part
title: "module agent-surface::error"
description: "The one error a tool call returns, whatever the interface."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-surface`](../agent-surface.md) › module `agent-surface::error`

# module `agent-surface::error`

- Kind: module
- Code: [`crates/agent-surface/src/error.rs`](../../../../crates/agent-surface/src/error.rs)

## What it does

> The one error a tool call returns, whatever the interface.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `agent-surface::a2a`](a2a.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/a2a/answer.rs:13`](../../../../crates/agent-surface/src/a2a/answer.rs#L13)
- [module `agent-surface::rest`](rest.md) · approximate · `use` line, path in the code, and 1 relation of a part inside · [`crates/agent-surface/src/rest/mod.rs:20`](../../../../crates/agent-surface/src/rest/mod.rs#L20)
- [module `agent-surface::tool`](tool.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/tool.rs:14`](../../../../crates/agent-surface/src/tool.rs#L14)
- [module `agent-surface::views`](views.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/views/openapi.rs:9`](../../../../crates/agent-surface/src/views/openapi.rs#L9)

Indirect: 4 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__a2a["module a2a"]
  crate__agent_surface__error["module error"]:::this
  crate__agent_surface__rest["module rest"]
  crate__agent_surface__tool["module tool"]
  crate__agent_surface__views["module views"]
  crate__agent_surface__a2a -.-> crate__agent_surface__error
  crate__agent_surface__rest -.-> crate__agent_surface__error
  crate__agent_surface__tool -.-> crate__agent_surface__error
  crate__agent_surface__views -.-> crate__agent_surface__error
  classDef this stroke-width:3px
```
