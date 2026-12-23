---
type: Part
title: "module agent-surface::a2a::error"
description: "The A2A errors of the JSON-RPC binding (A2A 1.0, sections 5.4 and 9.5): the codes, the `google.rpc.ErrorInfo` detail that each A2A error carries, the `google.rpc.BadRequest` detail of invalid params, and the outcome code of the usage report."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::a2a`](../a2a.md) › module `agent-surface::a2a::error`

# module `agent-surface::a2a::error`

- Kind: module
- Code: [`crates/agent-surface/src/a2a/error.rs`](../../../../../crates/agent-surface/src/a2a/error.rs)

## What it does

> The A2A errors of the JSON-RPC binding (A2A 1.0, sections 5.4 and 9.5):
> the codes, the `google.rpc.ErrorInfo` detail that each A2A error
> carries, the `google.rpc.BadRequest` detail of invalid params, and the
> outcome code of the usage report.

## Entry points and pages

None.

## Uses

- [module `agent-surface::rpc`](../rpc.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/a2a/error.rs:9`](../../../../../crates/agent-surface/src/a2a/error.rs#L9)

## Used by

- [module `agent-surface::a2a::list`](list.md) · approximate · `use` line · [`crates/agent-surface/src/a2a/list.rs:12`](../../../../../crates/agent-surface/src/a2a/list.rs#L12)
- [module `agent-surface::a2a::message`](message.md) · approximate · `use` line · [`crates/agent-surface/src/a2a/message.rs:17`](../../../../../crates/agent-surface/src/a2a/message.rs#L17)
- [module `agent-surface::a2a::methods`](methods.md) · approximate · `use` line · [`crates/agent-surface/src/a2a/methods.rs:10`](../../../../../crates/agent-surface/src/a2a/methods.rs#L10)
- [module `agent-surface::a2a::version`](version.md) · approximate · `use` line · [`crates/agent-surface/src/a2a/version.rs:13`](../../../../../crates/agent-surface/src/a2a/version.rs#L13)

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__a2a__error["module error"]:::this
  crate__agent_surface__a2a__list["module list"]
  crate__agent_surface__a2a__message["module message"]
  crate__agent_surface__a2a__methods["module methods"]
  crate__agent_surface__a2a__version["module version"]
  crate__agent_surface__rpc["module rpc"]:::outside
  crate__agent_surface__a2a__error -.-> crate__agent_surface__rpc
  crate__agent_surface__a2a__list -.-> crate__agent_surface__a2a__error
  crate__agent_surface__a2a__message -.-> crate__agent_surface__a2a__error
  crate__agent_surface__a2a__methods -.-> crate__agent_surface__a2a__error
  crate__agent_surface__a2a__version -.-> crate__agent_surface__a2a__error
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
