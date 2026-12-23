---
type: Part
title: "module agent-surface::testkit::paths"
description: "The check of `Paths`: every endpoint and document has its own path, and none of them hides the REST route of a tool (`Registry::handle` serves the endpoints and documents before the REST routes)."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::testkit`](../testkit.md) › module `agent-surface::testkit::paths`

# module `agent-surface::testkit::paths`

- Kind: module
- Code: [`crates/agent-surface/src/testkit/paths.rs`](../../../../../crates/agent-surface/src/testkit/paths.rs)

## What it does

> The check of `Paths`: every endpoint and document has its own path, and
> none of them hides the REST route of a tool (`Registry::handle` serves
> the endpoints and documents before the REST routes).

## Entry points and pages

None.

## Uses

- [module `agent-surface::registry`](../registry.md) · approximate · `use` line · [`crates/agent-surface/src/testkit/paths.rs:5`](../../../../../crates/agent-surface/src/testkit/paths.rs#L5)
- [module `agent-surface::rest`](../rest.md) · approximate · `use` line, path in the code, and 1 relation of a part inside · [`crates/agent-surface/src/testkit/paths.rs:6`](../../../../../crates/agent-surface/src/testkit/paths.rs#L6)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__registry["module registry"]:::outside
  crate__agent_surface__rest["module rest"]:::outside
  crate__agent_surface__testkit__paths["module paths"]:::this
  crate__agent_surface__testkit__paths -.-> crate__agent_surface__registry
  crate__agent_surface__testkit__paths -.-> crate__agent_surface__rest
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
