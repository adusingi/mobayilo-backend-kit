---
type: Part
title: "module agent-surface::mcp::era"
description: "Which protocol generation a request follows, and the rules for the `MCP-Protocol-Version`, `Mcp-Method` and `Mcp-Name` headers: required in 2026-07-28, checked against the body whenever they are present."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::mcp`](../mcp.md) › module `agent-surface::mcp::era`

# module `agent-surface::mcp::era`

- Kind: module
- Code: [`crates/agent-surface/src/mcp/era.rs`](../../../../../crates/agent-surface/src/mcp/era.rs)

## What it does

> Which protocol generation a request follows, and the rules for the
> `MCP-Protocol-Version`, `Mcp-Method` and `Mcp-Name` headers: required
> in 2026-07-28, checked against the body whenever they are present.

## Entry points and pages

None.

## Uses

- [module `agent-surface::http`](../http.md) · approximate · `use` line · [`crates/agent-surface/src/mcp/era.rs:10`](../../../../../crates/agent-surface/src/mcp/era.rs#L10)
- [module `agent-surface::mcp::rpc`](rpc.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/mcp/era.rs:8`](../../../../../crates/agent-surface/src/mcp/era.rs#L8)
- [module `agent-surface::text`](../text.md) · approximate · `use` line · [`crates/agent-surface/src/mcp/era.rs:11`](../../../../../crates/agent-surface/src/mcp/era.rs#L11)

Indirect: 1 more part, through the parts above.

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__http["module http"]:::outside
  crate__agent_surface__mcp__era["module era"]:::this
  crate__agent_surface__mcp__rpc["module rpc"]
  crate__agent_surface__text["module text"]:::outside
  crate__agent_surface__mcp__era -.-> crate__agent_surface__http
  crate__agent_surface__mcp__era -.-> crate__agent_surface__mcp__rpc
  crate__agent_surface__mcp__era -.-> crate__agent_surface__text
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
