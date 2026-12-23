---
type: Part
title: "module agent-surface::testkit::schemas"
description: "Schema rules: self-contained object schemas, every `$ref` resolves, and a resolver so that schemas from different documents compare."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::testkit`](../testkit.md) › module `agent-surface::testkit::schemas`

# module `agent-surface::testkit::schemas`

- Kind: module
- Code: [`crates/agent-surface/src/testkit/schemas.rs`](../../../../../crates/agent-surface/src/testkit/schemas.rs)

## What it does

> Schema rules: self-contained object schemas, every `$ref` resolves, and
> a resolver so that schemas from different documents compare.

## Entry points and pages

None.

## Uses

- [module `agent-surface::tool`](../tool.md) · approximate · `use` line · [`crates/agent-surface/src/testkit/schemas.rs:6`](../../../../../crates/agent-surface/src/testkit/schemas.rs#L6)
- [module `agent-surface::views`](../views.md) · approximate · `use` line · [`crates/agent-surface/src/testkit/schemas.rs:7`](../../../../../crates/agent-surface/src/testkit/schemas.rs#L7)

## Used by

- [module `agent-surface::testkit::outputs`](outputs.md) · approximate · `use` line · [`crates/agent-surface/src/testkit/outputs.rs:5`](../../../../../crates/agent-surface/src/testkit/outputs.rs#L5)
- [module `agent-surface::testkit::views`](views.md) · approximate · `use` line · [`crates/agent-surface/src/testkit/views.rs:8`](../../../../../crates/agent-surface/src/testkit/views.rs#L8)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__testkit__outputs["module outputs"]
  crate__agent_surface__testkit__schemas["module schemas"]:::this
  crate__agent_surface__testkit__views["module views"]
  crate__agent_surface__tool["module tool"]:::outside
  crate__agent_surface__views["module views"]:::outside
  crate__agent_surface__testkit__outputs -.-> crate__agent_surface__testkit__schemas
  crate__agent_surface__testkit__schemas -.-> crate__agent_surface__tool
  crate__agent_surface__testkit__schemas -.-> crate__agent_surface__views
  crate__agent_surface__testkit__views -.-> crate__agent_surface__testkit__schemas
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
