---
type: Part
title: "module agent-surface::rest::client"
description: "The REST request that carries a tool input: what a client sends, what `llms.txt` shows and what `testkit::check` puts through the router."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::rest`](../rest.md) › module `agent-surface::rest::client`

# module `agent-surface::rest::client`

- Kind: module
- Code: [`crates/agent-surface/src/rest/client.rs`](../../../../../crates/agent-surface/src/rest/client.rs)

## What it does

> The REST request that carries a tool input: what a client sends, what
> `llms.txt` shows and what `testkit::check` puts through the router.

## Entry points and pages

None.

## Uses

- [module `agent-surface::binding`](../binding.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/rest/client.rs:6`](../../../../../crates/agent-surface/src/rest/client.rs#L6)
- [module `agent-surface::error`](../error.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/rest/client.rs:7`](../../../../../crates/agent-surface/src/rest/client.rs#L7)
- [module `agent-surface::rest::route`](route.md) · approximate · `use` line · [`crates/agent-surface/src/rest/client.rs:8`](../../../../../crates/agent-surface/src/rest/client.rs#L8)
- [module `agent-surface::text`](../text.md) · approximate · `use` line · [`crates/agent-surface/src/rest/client.rs:9`](../../../../../crates/agent-surface/src/rest/client.rs#L9)
- [module `agent-surface::tool`](../tool.md) · approximate · `use` line · [`crates/agent-surface/src/rest/client.rs:10`](../../../../../crates/agent-surface/src/rest/client.rs#L10)

Indirect: 1 more part, through the parts above.

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__binding["module binding"]:::outside
  crate__agent_surface__error["module error"]:::outside
  crate__agent_surface__rest__client["module client"]:::this
  crate__agent_surface__rest__route["module route"]
  crate__agent_surface__text["module text"]:::outside
  crate__agent_surface__tool["module tool"]:::outside
  crate__agent_surface__rest__client -.-> crate__agent_surface__binding
  crate__agent_surface__rest__client -.-> crate__agent_surface__error
  crate__agent_surface__rest__client -.-> crate__agent_surface__rest__route
  crate__agent_surface__rest__client -.-> crate__agent_surface__text
  crate__agent_surface__rest__client -.-> crate__agent_surface__tool
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
