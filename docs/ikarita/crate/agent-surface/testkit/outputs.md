---
type: Part
title: "module agent-surface::testkit::outputs"
description: "The output side of one tool in every view, and the UTCP call template against the REST binding: the parts that the input checks of `super::views` do not reach."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::testkit`](../testkit.md) › module `agent-surface::testkit::outputs`

# module `agent-surface::testkit::outputs`

- Kind: module
- Code: [`crates/agent-surface/src/testkit/outputs.rs`](../../../../../crates/agent-surface/src/testkit/outputs.rs)

## What it does

> The output side of one tool in every view, and the UTCP call template
> against the REST binding: the parts that the input checks of
> [`super::views`] do not reach.

## Entry points and pages

None.

## Uses

- [module `agent-surface::binding`](../binding.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/testkit/outputs.rs:7`](../../../../../crates/agent-surface/src/testkit/outputs.rs#L7)
- [module `agent-surface::testkit::schemas`](schemas.md) · approximate · `use` line · [`crates/agent-surface/src/testkit/outputs.rs:5`](../../../../../crates/agent-surface/src/testkit/outputs.rs#L5)
- [module `agent-surface::testkit::views`](views.md) · approximate · `use` line · [`crates/agent-surface/src/testkit/outputs.rs:6`](../../../../../crates/agent-surface/src/testkit/outputs.rs#L6)
- [module `agent-surface::tool`](../tool.md) · approximate · `use` line · [`crates/agent-surface/src/testkit/outputs.rs:8`](../../../../../crates/agent-surface/src/testkit/outputs.rs#L8)

Indirect: 2 more parts, through the parts above.

## Used by

- [module `agent-surface::testkit::views`](views.md) · approximate · path in the code · [`crates/agent-surface/src/testkit/views.rs:90`](../../../../../crates/agent-surface/src/testkit/views.rs#L90)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__binding["module binding"]:::outside
  crate__agent_surface__testkit__outputs["module outputs"]:::this
  crate__agent_surface__testkit__schemas["module schemas"]
  crate__agent_surface__testkit__views["module views"]
  crate__agent_surface__tool["module tool"]:::outside
  crate__agent_surface__testkit__outputs -.-> crate__agent_surface__binding
  crate__agent_surface__testkit__outputs -.-> crate__agent_surface__testkit__schemas
  crate__agent_surface__testkit__outputs -.-> crate__agent_surface__testkit__views
  crate__agent_surface__testkit__outputs -.-> crate__agent_surface__tool
  crate__agent_surface__testkit__views -.-> crate__agent_surface__testkit__outputs
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
