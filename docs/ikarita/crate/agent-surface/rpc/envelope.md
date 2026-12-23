---
type: Part
title: "module agent-surface::rpc::envelope"
description: "The JSON-RPC message of one POST, parsed once."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::rpc`](../rpc.md) › module `agent-surface::rpc::envelope`

# module `agent-surface::rpc::envelope`

- Kind: module
- Code: [`crates/agent-surface/src/rpc/envelope.rs`](../../../../../crates/agent-surface/src/rpc/envelope.rs)

## What it does

> The JSON-RPC message of one POST, parsed once. The dispatcher, the usage
> report and [`Registry::target`](crate::Registry::target) all read this
> value, so they cannot disagree about the call (a repeated key counts
> once, with its last value).

## Entry points and pages

None.

## Uses

- [module `agent-surface::text`](../text.md) · approximate · `use` line · [`crates/agent-surface/src/rpc/envelope.rs:9`](../../../../../crates/agent-surface/src/rpc/envelope.rs#L9)

## Used by

- [module `agent-surface::a2a`](../a2a.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/a2a/mod.rs:40`](../../../../../crates/agent-surface/src/a2a/mod.rs#L40)
- [module `agent-surface::mcp`](../mcp.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/mcp/mod.rs:41`](../../../../../crates/agent-surface/src/mcp/mod.rs#L41)
- [module `agent-surface::testkit`](../testkit.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/testkit/a2a.rs:14`](../../../../../crates/agent-surface/src/testkit/a2a.rs#L14)

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__a2a["module a2a"]:::outside
  crate__agent_surface__mcp["module mcp"]:::outside
  crate__agent_surface__rpc__envelope["module envelope"]:::this
  crate__agent_surface__testkit["module testkit"]:::outside
  crate__agent_surface__text["module text"]:::outside
  crate__agent_surface__a2a -.-> crate__agent_surface__rpc__envelope
  crate__agent_surface__mcp -.-> crate__agent_surface__rpc__envelope
  crate__agent_surface__rpc__envelope -.-> crate__agent_surface__text
  crate__agent_surface__testkit -.-> crate__agent_surface__rpc__envelope
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
