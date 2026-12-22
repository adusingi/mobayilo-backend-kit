---
type: Part
title: "module agent-surface::mcp::usage"
description: "What an MCP request puts in the usage report: the call (a registry tool, `initialize` or `unknown`) and the client name."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::mcp`](../mcp.md) › module `agent-surface::mcp::usage`

# module `agent-surface::mcp::usage`

- Kind: module
- Code: [`crates/agent-surface/src/mcp/usage.rs`](../../../../../crates/agent-surface/src/mcp/usage.rs)

## What it does

> What an MCP request puts in the usage report: the call (a registry tool,
> `initialize` or `unknown`) and the client name. Only `initialize` and
> `tools/call` are reported. The values are the ones that the dispatcher
> uses ([`super::envelope`]); a notification runs nothing and gives no
> report.

## Entry points and pages

None.

## Uses

- [module `agent-surface::mcp::methods`](methods.md) · approximate · `use` line · [`crates/agent-surface/src/mcp/usage.rs:9`](../../../../../crates/agent-surface/src/mcp/usage.rs#L9)
- [module `agent-surface::registry`](../registry.md) · approximate · `use` line · [`crates/agent-surface/src/mcp/usage.rs:10`](../../../../../crates/agent-surface/src/mcp/usage.rs#L10)

Indirect: 6 more parts, through the parts above.

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__mcp__methods["module methods"]
  crate__agent_surface__mcp__usage["module usage"]:::this
  crate__agent_surface__registry["module registry"]:::outside
  crate__agent_surface__mcp__usage -.-> crate__agent_surface__mcp__methods
  crate__agent_surface__mcp__usage -.-> crate__agent_surface__registry
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
