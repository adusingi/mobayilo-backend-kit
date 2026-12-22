---
type: Part
title: "module agent-surface::text"
description: "Text from the host, the registry or the caller, made safe for the place where it goes: a header value, an error message, a URL path segment or a shell word."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-surface`](../agent-surface.md) › module `agent-surface::text`

# module `agent-surface::text`

- Kind: module
- Code: [`crates/agent-surface/src/text.rs`](../../../../crates/agent-surface/src/text.rs)

## What it does

> Text from the host, the registry or the caller, made safe for the place
> where it goes: a header value, an error message, a URL path segment or
> a shell word. Each rule lives here once.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `agent-surface::http`](http.md) · approximate · path in the code · [`crates/agent-surface/src/http.rs:155`](../../../../crates/agent-surface/src/http.rs#L155)
- [module `agent-surface::mcp`](mcp.md) · approximate · `use` line, and 4 relations of parts inside · [`crates/agent-surface/src/mcp/mod.rs:45`](../../../../crates/agent-surface/src/mcp/mod.rs#L45)
- [module `agent-surface::rest`](rest.md) · approximate · `use` line, and 2 relations of parts inside · [`crates/agent-surface/src/rest/mod.rs:25`](../../../../crates/agent-surface/src/rest/mod.rs#L25)
- [module `agent-surface::tool`](tool.md) · approximate · `use` line · [`crates/agent-surface/src/tool.rs:16`](../../../../crates/agent-surface/src/tool.rs#L16)
- [module `agent-surface::views`](views.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/views/llms.rs:17`](../../../../crates/agent-surface/src/views/llms.rs#L17)

Indirect: 3 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__http["module http"]
  crate__agent_surface__mcp["module mcp"]
  crate__agent_surface__rest["module rest"]
  crate__agent_surface__text["module text"]:::this
  crate__agent_surface__tool["module tool"]
  crate__agent_surface__views["module views"]
  crate__agent_surface__http -.-> crate__agent_surface__text
  crate__agent_surface__mcp -.-> crate__agent_surface__text
  crate__agent_surface__rest -.-> crate__agent_surface__text
  crate__agent_surface__tool -.-> crate__agent_surface__text
  crate__agent_surface__views -.-> crate__agent_surface__text
  classDef this stroke-width:3px
```
