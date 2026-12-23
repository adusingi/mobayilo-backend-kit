---
type: Part
title: "module agent-surface::a2a::answer"
description: "The results of `SendMessage` as A2A 1.0 writes them (ProtoJSON: field names in lowerCamelCase, enums by their proto names, an empty optional field left out): a finished `Task`, or a `Message` from the agent."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::a2a`](../a2a.md) › module `agent-surface::a2a::answer`

# module `agent-surface::a2a::answer`

- Kind: module
- Code: [`crates/agent-surface/src/a2a/answer.rs`](../../../../../crates/agent-surface/src/a2a/answer.rs)

## What it does

> The results of `SendMessage` as A2A 1.0 writes them (ProtoJSON: field
> names in lowerCamelCase, enums by their proto names, an empty optional
> field left out): a finished `Task`, or a `Message` from the agent. The
> tool output is embedded as the raw JSON that the tool wrote, so it keeps
> its bytes, as in MCP and REST.
>
> Every identifier is 128 random bits from the host (`getrandom`), made
> before the tool runs. There is no timestamp: the crate has no clock.

## Entry points and pages

None.

## Uses

- [module `agent-surface::error`](../error.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/a2a/answer.rs:13`](../../../../../crates/agent-surface/src/a2a/answer.rs#L13)

## Used by

- [module `agent-surface::a2a::methods`](methods.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/a2a/methods.rs:9`](../../../../../crates/agent-surface/src/a2a/methods.rs#L9)

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__a2a__answer["module answer"]:::this
  crate__agent_surface__a2a__methods["module methods"]
  crate__agent_surface__error["module error"]:::outside
  crate__agent_surface__a2a__answer -.-> crate__agent_surface__error
  crate__agent_surface__a2a__methods -.-> crate__agent_surface__a2a__answer
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
