---
type: Part
title: "module agent-surface::mcp::rpc"
description: "The MCP rules for a JSON-RPC error: the two codes of MCP 2026-07-28, the outcome code of the usage report, and the HTTP status that each era wants."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::mcp`](../mcp.md) › module `agent-surface::mcp::rpc`

# module `agent-surface::mcp::rpc`

- Kind: module
- Code: [`crates/agent-surface/src/mcp/rpc.rs`](../../../../../crates/agent-surface/src/mcp/rpc.rs)

## What it does

> The MCP rules for a JSON-RPC error: the two codes of MCP 2026-07-28,
> the outcome code of the usage report, and the HTTP status that each era
> wants. The error body itself is shared ([`crate::rpc`]).

## Entry points and pages

None.

## Uses

- [module `agent-surface::http`](../http.md) · approximate · `use` line · [`crates/agent-surface/src/mcp/rpc.rs:13`](../../../../../crates/agent-surface/src/mcp/rpc.rs#L13)
- [module `agent-surface::rpc`](../rpc.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/mcp/rpc.rs:8`](../../../../../crates/agent-surface/src/mcp/rpc.rs#L8)
- [module `agent-surface::text`](../text.md) · approximate · `use` line · [`crates/agent-surface/src/mcp/rpc.rs:15`](../../../../../crates/agent-surface/src/mcp/rpc.rs#L15)

## Used by

- [module `agent-surface::mcp::era`](era.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/mcp/era.rs:8`](../../../../../crates/agent-surface/src/mcp/era.rs#L8)
- [module `agent-surface::mcp::methods`](methods.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/mcp/methods.rs:9`](../../../../../crates/agent-surface/src/mcp/methods.rs#L9)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__http["module http"]:::outside
  crate__agent_surface__mcp__era["module era"]
  crate__agent_surface__mcp__methods["module methods"]
  crate__agent_surface__mcp__rpc["module rpc"]:::this
  crate__agent_surface__rpc["module rpc"]:::outside
  crate__agent_surface__text["module text"]:::outside
  crate__agent_surface__mcp__era -.-> crate__agent_surface__mcp__rpc
  crate__agent_surface__mcp__methods -.-> crate__agent_surface__mcp__rpc
  crate__agent_surface__mcp__rpc -.-> crate__agent_surface__http
  crate__agent_surface__mcp__rpc -.-> crate__agent_surface__rpc
  crate__agent_surface__mcp__rpc -.-> crate__agent_surface__text
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
