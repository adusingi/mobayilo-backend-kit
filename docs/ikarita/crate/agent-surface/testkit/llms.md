---
type: Part
title: "module agent-surface::testkit::llms"
description: "The `curl` line of `llms.txt`, sent through the router: it must give back the tool's example input."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::testkit`](../testkit.md) › module `agent-surface::testkit::llms`

# module `agent-surface::testkit::llms`

- Kind: module
- Code: [`crates/agent-surface/src/testkit/llms.rs`](../../../../../crates/agent-surface/src/testkit/llms.rs)

## What it does

> The `curl` line of `llms.txt`, sent through the router: it must give
> back the tool's example input. So what an agent copies from the guide
> is checked, not a request that the checker builds with its own rule.

## Entry points and pages

None.

## Uses

- [module `agent-surface::registry`](../registry.md) · approximate · `use` line · [`crates/agent-surface/src/testkit/llms.rs:6`](../../../../../crates/agent-surface/src/testkit/llms.rs#L6)
- [module `agent-surface::rest`](../rest.md) · approximate · `use` line, path in the code, and 1 relation of a part inside · [`crates/agent-surface/src/testkit/llms.rs:7`](../../../../../crates/agent-surface/src/testkit/llms.rs#L7)
- [module `agent-surface::testkit::views`](views.md) · approximate · `use` line · [`crates/agent-surface/src/testkit/llms.rs:5`](../../../../../crates/agent-surface/src/testkit/llms.rs#L5)
- [module `agent-surface::tool`](../tool.md) · approximate · `use` line · [`crates/agent-surface/src/testkit/llms.rs:8`](../../../../../crates/agent-surface/src/testkit/llms.rs#L8)

Indirect: 4 more parts, through the parts above.

## Used by

- [module `agent-surface::testkit::a2a`](a2a.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/testkit/a2a.rs:10`](../../../../../crates/agent-surface/src/testkit/a2a.rs#L10)

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__registry["module registry"]:::outside
  crate__agent_surface__rest["module rest"]:::outside
  crate__agent_surface__testkit__a2a["module a2a"]
  crate__agent_surface__testkit__llms["module llms"]:::this
  crate__agent_surface__testkit__views["module views"]
  crate__agent_surface__tool["module tool"]:::outside
  crate__agent_surface__testkit__a2a -.-> crate__agent_surface__testkit__llms
  crate__agent_surface__testkit__llms -.-> crate__agent_surface__registry
  crate__agent_surface__testkit__llms -.-> crate__agent_surface__rest
  crate__agent_surface__testkit__llms -.-> crate__agent_surface__testkit__views
  crate__agent_surface__testkit__llms -.-> crate__agent_surface__tool
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
