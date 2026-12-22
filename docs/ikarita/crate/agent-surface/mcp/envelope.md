---
type: Part
title: "module agent-surface::mcp::envelope"
description: "The JSON-RPC message of one POST, parsed once."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::mcp`](../mcp.md) › module `agent-surface::mcp::envelope`

# module `agent-surface::mcp::envelope`

- Kind: module
- Code: [`crates/agent-surface/src/mcp/envelope.rs`](../../../../../crates/agent-surface/src/mcp/envelope.rs)

## What it does

> The JSON-RPC message of one POST, parsed once. The dispatcher, the usage
> report and [`Registry::target`](crate::Registry::target) all read this
> value, so they cannot disagree about the call (a repeated key counts
> once, with its last value).

## Entry points and pages

None.

## Uses

- [module `agent-surface::mcp::methods`](methods.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/mcp/envelope.rs:9`](../../../../../crates/agent-surface/src/mcp/envelope.rs#L9)
- [module `agent-surface::mcp::rpc`](rpc.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/mcp/envelope.rs:10`](../../../../../crates/agent-surface/src/mcp/envelope.rs#L10)
- [module `agent-surface::text`](../text.md) · approximate · `use` line · [`crates/agent-surface/src/mcp/envelope.rs:11`](../../../../../crates/agent-surface/src/mcp/envelope.rs#L11)

Indirect: 5 more parts, through the parts above.

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__mcp__envelope["module envelope"]:::this
  crate__agent_surface__mcp__methods["module methods"]
  crate__agent_surface__mcp__rpc["module rpc"]
  crate__agent_surface__text["module text"]:::outside
  crate__agent_surface__mcp__envelope -.-> crate__agent_surface__mcp__methods
  crate__agent_surface__mcp__envelope -.-> crate__agent_surface__mcp__rpc
  crate__agent_surface__mcp__envelope -.-> crate__agent_surface__text
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
