---
type: Part
title: "module agent-surface::testkit"
description: "A check of any registry, for the product's own tests (feature `testkit`)."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-surface`](../agent-surface.md) › module `agent-surface::testkit`

# module `agent-surface::testkit`

- Kind: module
- Code: [`crates/agent-surface/src/testkit/mod.rs`](../../../../crates/agent-surface/src/testkit/mod.rs)

## What it does

> A check of any registry, for the product's own tests (feature `testkit`).
>
> ```ignore
> #[test]
> fn the_registry_has_no_drift() {
>     agent_surface::testkit::check(&REGISTRY).unwrap();
> }
> ```

## Entry points and pages

None.

## Uses

- [module `agent-surface::binding`](binding.md) · approximate · 2 relations of parts inside · [`crates/agent-surface/src/testkit/outputs.rs:7`](../../../../crates/agent-surface/src/testkit/outputs.rs#L7)
- [module `agent-surface::registry`](registry.md) · approximate · `use` line, and 2 relations of parts inside · [`crates/agent-surface/src/testkit/mod.rs:20`](../../../../crates/agent-surface/src/testkit/mod.rs#L20)
- [module `agent-surface::rest`](rest.md) · approximate · 2 relations of parts inside · [`crates/agent-surface/src/testkit/llms.rs:7`](../../../../crates/agent-surface/src/testkit/llms.rs#L7)
- [module `agent-surface::tool`](tool.md) · approximate · `use` line, and 3 relations of parts inside · [`crates/agent-surface/src/testkit/mod.rs:21`](../../../../crates/agent-surface/src/testkit/mod.rs#L21)
- [module `agent-surface::views`](views.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/testkit/schemas.rs:7`](../../../../crates/agent-surface/src/testkit/schemas.rs#L7)

Indirect: 6 more parts, through the parts above.

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__binding["module binding"]
  crate__agent_surface__registry["module registry"]
  crate__agent_surface__rest["module rest"]
  crate__agent_surface__testkit["module testkit"]:::this
  crate__agent_surface__tool["module tool"]
  crate__agent_surface__views["module views"]
  crate__agent_surface__testkit -.-> crate__agent_surface__binding
  crate__agent_surface__testkit -.-> crate__agent_surface__registry
  crate__agent_surface__testkit -.-> crate__agent_surface__rest
  crate__agent_surface__testkit -.-> crate__agent_surface__tool
  crate__agent_surface__testkit -.-> crate__agent_surface__views
  classDef this stroke-width:3px
```

## Inside

This part has 4 parts inside, 5 related parts outside and 14 relations.

```mermaid
flowchart TB
  crate__agent_surface__binding["module binding"]:::outside
  crate__agent_surface__registry["module registry"]:::outside
  crate__agent_surface__rest["module rest"]:::outside
  crate__agent_surface__tool["module tool"]:::outside
  crate__agent_surface__views["module views"]:::outside
  subgraph crate__agent_surface__testkit ["module testkit"]
    crate__agent_surface__testkit__llms["module llms"]
    crate__agent_surface__testkit__outputs["module outputs"]
    crate__agent_surface__testkit__schemas["module schemas"]
    crate__agent_surface__testkit__views["module views"]
  end
  crate__agent_surface__testkit__llms -.-> crate__agent_surface__registry
  crate__agent_surface__testkit__llms -.-> crate__agent_surface__rest
  crate__agent_surface__testkit__llms -.-> crate__agent_surface__testkit__views
  crate__agent_surface__testkit__llms -.-> crate__agent_surface__tool
  crate__agent_surface__testkit__outputs -.-> crate__agent_surface__binding
  crate__agent_surface__testkit__outputs -.-> crate__agent_surface__testkit__schemas
  crate__agent_surface__testkit__outputs -.-> crate__agent_surface__testkit__views
  crate__agent_surface__testkit__outputs -.-> crate__agent_surface__tool
  crate__agent_surface__testkit__schemas -.-> crate__agent_surface__tool
  crate__agent_surface__testkit__schemas -.-> crate__agent_surface__views
  crate__agent_surface__testkit__views -.-> crate__agent_surface__binding
  crate__agent_surface__testkit__views -.-> crate__agent_surface__registry
  crate__agent_surface__testkit__views -.-> crate__agent_surface__testkit__outputs
  crate__agent_surface__testkit__views -.-> crate__agent_surface__testkit__schemas
  classDef outside stroke-dasharray:4 3
```

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `agent-surface::testkit::llms`](testkit/llms.md) · The `curl` line of `llms.txt`, sent through the router: it must give back the tool's example input. · uses 4, used by 0

### Row 2

- [module `agent-surface::testkit::views`](testkit/views.md) · Drift between the views: every view lists the registry's tools, in the same order, with the same input schema and the same token rule. · uses 4, used by 2

### Row 3

- [module `agent-surface::testkit::outputs`](testkit/outputs.md) · The output side of one tool in every view, and the UTCP call template against the REST binding: the parts that the input checks of `super::views` do not reach. · uses 4, used by 1
- [module `agent-surface::testkit::schemas`](testkit/schemas.md) · Schema rules: self-contained object schemas, every `$ref` resolves, and a resolver so that schemas from different documents compare. · uses 2, used by 2
