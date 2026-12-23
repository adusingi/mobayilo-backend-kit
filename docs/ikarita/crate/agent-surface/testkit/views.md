---
type: Part
title: "module agent-surface::testkit::views"
description: "Drift between the views: every view lists the registry's tools, in the same order, with the same input schema and the same token rule."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::testkit`](../testkit.md) › module `agent-surface::testkit::views`

# module `agent-surface::testkit::views`

- Kind: module
- Code: [`crates/agent-surface/src/testkit/views.rs`](../../../../../crates/agent-surface/src/testkit/views.rs)

## What it does

> Drift between the views: every view lists the registry's tools, in the
> same order, with the same input schema and the same token rule.

## Entry points and pages

None.

## Uses

- [module `agent-surface::binding`](../binding.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/testkit/views.rs:9`](../../../../../crates/agent-surface/src/testkit/views.rs#L9)
- [module `agent-surface::registry`](../registry.md) · approximate · `use` line · [`crates/agent-surface/src/testkit/views.rs:10`](../../../../../crates/agent-surface/src/testkit/views.rs#L10)
- [module `agent-surface::testkit::outputs`](outputs.md) · approximate · path in the code · [`crates/agent-surface/src/testkit/views.rs:90`](../../../../../crates/agent-surface/src/testkit/views.rs#L90)
- [module `agent-surface::testkit::schemas`](schemas.md) · approximate · `use` line · [`crates/agent-surface/src/testkit/views.rs:8`](../../../../../crates/agent-surface/src/testkit/views.rs#L8)

Indirect: 2 more parts, through the parts above.

## Used by

- [module `agent-surface::testkit::a2a`](a2a.md) · approximate · `use` line · [`crates/agent-surface/src/testkit/a2a.rs:11`](../../../../../crates/agent-surface/src/testkit/a2a.rs#L11)
- [module `agent-surface::testkit::llms`](llms.md) · approximate · `use` line · [`crates/agent-surface/src/testkit/llms.rs:5`](../../../../../crates/agent-surface/src/testkit/llms.rs#L5)
- [module `agent-surface::testkit::outputs`](outputs.md) · approximate · `use` line · [`crates/agent-surface/src/testkit/outputs.rs:6`](../../../../../crates/agent-surface/src/testkit/outputs.rs#L6)

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__binding["module binding"]:::outside
  crate__agent_surface__registry["module registry"]:::outside
  crate__agent_surface__testkit__a2a["module a2a"]
  crate__agent_surface__testkit__llms["module llms"]
  crate__agent_surface__testkit__outputs["module outputs"]
  crate__agent_surface__testkit__schemas["module schemas"]
  crate__agent_surface__testkit__views["module views"]:::this
  crate__agent_surface__testkit__a2a -.-> crate__agent_surface__testkit__views
  crate__agent_surface__testkit__llms -.-> crate__agent_surface__testkit__views
  crate__agent_surface__testkit__outputs -.-> crate__agent_surface__testkit__views
  crate__agent_surface__testkit__views -.-> crate__agent_surface__binding
  crate__agent_surface__testkit__views -.-> crate__agent_surface__registry
  crate__agent_surface__testkit__views -.-> crate__agent_surface__testkit__outputs
  crate__agent_surface__testkit__views -.-> crate__agent_surface__testkit__schemas
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
