---
type: Part
title: "module agent-surface::mcp::rpc"
description: "JSON-RPC 2.0 errors and responses, with the HTTP status that each era wants."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::mcp`](../mcp.md) › module `agent-surface::mcp::rpc`

# module `agent-surface::mcp::rpc`

- Kind: module
- Code: [`crates/agent-surface/src/mcp/rpc.rs`](../../../../../crates/agent-surface/src/mcp/rpc.rs)

## What it does

> JSON-RPC 2.0 errors and responses, with the HTTP status that each era wants.

## Entry points and pages

None.

## Uses

- [module `agent-surface::http`](../http.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/mcp/rpc.rs:8`](../../../../../crates/agent-surface/src/mcp/rpc.rs#L8)
- [module `agent-surface::text`](../text.md) · approximate · `use` line · [`crates/agent-surface/src/mcp/rpc.rs:9`](../../../../../crates/agent-surface/src/mcp/rpc.rs#L9)

## Used by

- [module `agent-surface::mcp::envelope`](envelope.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/mcp/envelope.rs:10`](../../../../../crates/agent-surface/src/mcp/envelope.rs#L10)
- [module `agent-surface::mcp::era`](era.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/mcp/era.rs:8`](../../../../../crates/agent-surface/src/mcp/era.rs#L8)
- [module `agent-surface::mcp::methods`](methods.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/mcp/methods.rs:9`](../../../../../crates/agent-surface/src/mcp/methods.rs#L9)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__http["module http"]:::outside
  crate__agent_surface__mcp__envelope["module envelope"]
  crate__agent_surface__mcp__era["module era"]
  crate__agent_surface__mcp__methods["module methods"]
  crate__agent_surface__mcp__rpc["module rpc"]:::this
  crate__agent_surface__text["module text"]:::outside
  crate__agent_surface__mcp__envelope -.-> crate__agent_surface__mcp__rpc
  crate__agent_surface__mcp__era -.-> crate__agent_surface__mcp__rpc
  crate__agent_surface__mcp__methods -.-> crate__agent_surface__mcp__rpc
  crate__agent_surface__mcp__rpc -.-> crate__agent_surface__http
  crate__agent_surface__mcp__rpc -.-> crate__agent_surface__text
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
