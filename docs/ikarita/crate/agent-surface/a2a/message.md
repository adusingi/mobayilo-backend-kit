---
type: Part
title: "module agent-surface::a2a::message"
description: "The params of an A2A `SendMessage` (`SendMessageRequest`), read once: a skill call (exactly one data part `{ \"skill\", \"input\" }`) or a message with text only."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::a2a`](../a2a.md) › module `agent-surface::a2a::message`

# module `agent-surface::a2a::message`

- Kind: module
- Code: [`crates/agent-surface/src/a2a/message.rs`](../../../../../crates/agent-surface/src/a2a/message.rs)

## What it does

> The params of an A2A `SendMessage` (`SendMessageRequest`), read once:
> a skill call (exactly one data part `{ "skill", "input" }`) or a message
> with text only. The dispatcher, the usage report, `Registry::target` and
> `testkit::check` all read a message with this code.
>
> A data part is a `google.protobuf.Value`, so a protobuf client (the SDK
> of the standard) sends every number as a double: `2` arrives as `2.0`.
> The input reads an exact integer double as an integer ([`integral`]).
>
> A2A 1.0 has no field that names a skill, so the data part is the form of
> the `skill-call/v1` card extension. Every part with another media type
> is refused, so that a form that the standard agrees on later can be
> accepted beside this one without a change of meaning.

## Entry points and pages

None.

## Uses

- [module `agent-surface::a2a::error`](error.md) · approximate · `use` line · [`crates/agent-surface/src/a2a/message.rs:17`](../../../../../crates/agent-surface/src/a2a/message.rs#L17)
- [module `agent-surface::rpc`](../rpc.md) · approximate · `use` line · [`crates/agent-surface/src/a2a/message.rs:19`](../../../../../crates/agent-surface/src/a2a/message.rs#L19)
- [module `agent-surface::text`](../text.md) · approximate · `use` line · [`crates/agent-surface/src/a2a/message.rs:20`](../../../../../crates/agent-surface/src/a2a/message.rs#L20)

## Used by

- [module `agent-surface::a2a::methods`](methods.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/a2a/methods.rs:12`](../../../../../crates/agent-surface/src/a2a/methods.rs#L12)

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__a2a__error["module error"]
  crate__agent_surface__a2a__message["module message"]:::this
  crate__agent_surface__a2a__methods["module methods"]
  crate__agent_surface__rpc["module rpc"]:::outside
  crate__agent_surface__text["module text"]:::outside
  crate__agent_surface__a2a__message -.-> crate__agent_surface__a2a__error
  crate__agent_surface__a2a__message -.-> crate__agent_surface__rpc
  crate__agent_surface__a2a__message -.-> crate__agent_surface__text
  crate__agent_surface__a2a__methods -.-> crate__agent_surface__a2a__message
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
