---
type: Part
title: "module agent-surface::mcp::origin"
description: "The browser side of the MCP endpoint: the origin rule against DNS rebinding, and the CORS preflight."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::mcp`](../mcp.md) › module `agent-surface::mcp::origin`

# module `agent-surface::mcp::origin`

- Kind: module
- Code: [`crates/agent-surface/src/mcp/origin.rs`](../../../../../crates/agent-surface/src/mcp/origin.rs)

## What it does

> The browser side of the MCP endpoint: the origin rule against DNS
> rebinding, and the CORS preflight.

## Entry points and pages

None.

## Uses

- [module `agent-surface::http`](../http.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/mcp/origin.rs:4`](../../../../../crates/agent-surface/src/mcp/origin.rs#L4)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__http["module http"]:::outside
  crate__agent_surface__mcp__origin["module origin"]:::this
  crate__agent_surface__mcp__origin -.-> crate__agent_surface__http
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
