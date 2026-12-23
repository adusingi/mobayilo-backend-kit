---
type: Part
title: "module agent-surface::a2a::version"
description: "The `A2A-Version` rule (A2A 1.0, section 3.6): the header, else the query parameter of the same name; only major and minor count (`1.0.1` is `1.0`); an absent or empty value means 0.3."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::a2a`](../a2a.md) › module `agent-surface::a2a::version`

# module `agent-surface::a2a::version`

- Kind: module
- Code: [`crates/agent-surface/src/a2a/version.rs`](../../../../../crates/agent-surface/src/a2a/version.rs)

## What it does

> The `A2A-Version` rule (A2A 1.0, section 3.6): the header, else the
> query parameter of the same name; only major and minor count (`1.0.1`
> is `1.0`); an absent or empty value means 0.3. This server speaks 1.0
> only.
>
> A second copy is refused, as at `/mcp`: two headers, two query
> parameters, or a header and a query parameter that differ. A gateway
> that reads another copy than this server must not see another version.

## Entry points and pages

None.

## Uses

- [module `agent-surface::a2a::error`](error.md) · approximate · `use` line · [`crates/agent-surface/src/a2a/version.rs:13`](../../../../../crates/agent-surface/src/a2a/version.rs#L13)
- [module `agent-surface::http`](../http.md) · approximate · `use` line · [`crates/agent-surface/src/a2a/version.rs:14`](../../../../../crates/agent-surface/src/a2a/version.rs#L14)
- [module `agent-surface::rpc`](../rpc.md) · approximate · `use` line · [`crates/agent-surface/src/a2a/version.rs:15`](../../../../../crates/agent-surface/src/a2a/version.rs#L15)
- [module `agent-surface::text`](../text.md) · approximate · `use` line · [`crates/agent-surface/src/a2a/version.rs:16`](../../../../../crates/agent-surface/src/a2a/version.rs#L16)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__a2a__error["module error"]
  crate__agent_surface__a2a__version["module version"]:::this
  crate__agent_surface__http["module http"]:::outside
  crate__agent_surface__rpc["module rpc"]:::outside
  crate__agent_surface__text["module text"]:::outside
  crate__agent_surface__a2a__version -.-> crate__agent_surface__a2a__error
  crate__agent_surface__a2a__version -.-> crate__agent_surface__http
  crate__agent_surface__a2a__version -.-> crate__agent_surface__rpc
  crate__agent_surface__a2a__version -.-> crate__agent_surface__text
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
