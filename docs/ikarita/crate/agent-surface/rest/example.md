---
type: Part
title: "module agent-surface::rest::example"
description: "The REST request that carries a tool's example input: the one rule that `llms.txt` shows and that `testkit::check` sends through the router."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::rest`](../rest.md) › module `agent-surface::rest::example`

# module `agent-surface::rest::example`

- Kind: module
- Code: [`crates/agent-surface/src/rest/example.rs`](../../../../../crates/agent-surface/src/rest/example.rs)

## What it does

> The REST request that carries a tool's example input: the one rule that
> `llms.txt` shows and that `testkit::check` sends through the router.

## Entry points and pages

None.

## Uses

- [module `agent-surface::binding`](../binding.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/rest/example.rs:6`](../../../../../crates/agent-surface/src/rest/example.rs#L6)
- [module `agent-surface::text`](../text.md) · approximate · `use` line · [`crates/agent-surface/src/rest/example.rs:7`](../../../../../crates/agent-surface/src/rest/example.rs#L7)
- [module `agent-surface::tool`](../tool.md) · approximate · `use` line · [`crates/agent-surface/src/rest/example.rs:8`](../../../../../crates/agent-surface/src/rest/example.rs#L8)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__binding["module binding"]:::outside
  crate__agent_surface__rest__example["module example"]:::this
  crate__agent_surface__text["module text"]:::outside
  crate__agent_surface__tool["module tool"]:::outside
  crate__agent_surface__rest__example -.-> crate__agent_surface__binding
  crate__agent_surface__rest__example -.-> crate__agent_surface__text
  crate__agent_surface__rest__example -.-> crate__agent_surface__tool
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
