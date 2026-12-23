---
type: Part
title: "module agent-surface::a2a::list"
description: "`ListTasks` (A2A 1.0, `ListTasksRequest`): an empty page, because no task is kept, after a check of every filter, as the standard asks (3.3.2)."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::a2a`](../a2a.md) › module `agent-surface::a2a::list`

# module `agent-surface::a2a::list`

- Kind: module
- Code: [`crates/agent-surface/src/a2a/list.rs`](../../../../../crates/agent-surface/src/a2a/list.rs)

## What it does

> `ListTasks` (A2A 1.0, `ListTasksRequest`): an empty page, because no task
> is kept, after a check of every filter, as the standard asks (3.3.2). A
> bad filter is `-32602` with its field, not an empty list.
>
> Integers are read as ProtoJSON numbers: `10` and `10.0` are the same
> `int32`. The two SDK clients send integers; a protobuf parser also
> accepts the double.

## Entry points and pages

None.

## Uses

- [module `agent-surface::a2a::error`](error.md) · approximate · `use` line · [`crates/agent-surface/src/a2a/list.rs:12`](../../../../../crates/agent-surface/src/a2a/list.rs#L12)
- [module `agent-surface::rpc`](../rpc.md) · approximate · `use` line · [`crates/agent-surface/src/a2a/list.rs:13`](../../../../../crates/agent-surface/src/a2a/list.rs#L13)

## Used by

- [module `agent-surface::a2a::methods`](methods.md) · approximate · path in the code · [`crates/agent-surface/src/a2a/methods.rs:60`](../../../../../crates/agent-surface/src/a2a/methods.rs#L60)

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__a2a__error["module error"]
  crate__agent_surface__a2a__list["module list"]:::this
  crate__agent_surface__a2a__methods["module methods"]
  crate__agent_surface__rpc["module rpc"]:::outside
  crate__agent_surface__a2a__list -.-> crate__agent_surface__a2a__error
  crate__agent_surface__a2a__list -.-> crate__agent_surface__rpc
  crate__agent_surface__a2a__methods -.-> crate__agent_surface__a2a__list
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
