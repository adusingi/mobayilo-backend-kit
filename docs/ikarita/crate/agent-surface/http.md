---
type: Part
title: "module agent-surface::http"
description: "The plain request and response structs of the crate, the host's access decision and the usage report."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-surface`](../agent-surface.md) › module `agent-surface::http`

# module `agent-surface::http`

- Kind: module
- Code: [`crates/agent-surface/src/http.rs`](../../../../crates/agent-surface/src/http.rs)

## What it does

> The plain request and response structs of the crate, the host's access
> decision and the usage report. No HTTP library: the host copies its own
> request into [`Request`] and its answer out of [`Response`].

## Entry points and pages

None.

## Uses

- [module `agent-surface::text`](text.md) · approximate · path in the code · [`crates/agent-surface/src/http.rs:155`](../../../../crates/agent-surface/src/http.rs#L155)

## Used by

- [module `agent-surface::mcp`](mcp.md) · approximate · `use` line, path in the code, and 3 relations of parts inside · [`crates/agent-surface/src/mcp/mod.rs:39`](../../../../crates/agent-surface/src/mcp/mod.rs#L39)
- [module `agent-surface::rest`](rest.md) · approximate · `use` line, path in the code, and 1 relation of a part inside · [`crates/agent-surface/src/rest/mod.rs:22`](../../../../crates/agent-surface/src/rest/mod.rs#L22)
- [module `agent-surface::rpc`](rpc.md) · approximate · `use` line, path in the code, and 2 relations of parts inside · [`crates/agent-surface/src/rpc/mod.rs:14`](../../../../crates/agent-surface/src/rpc/mod.rs#L14)
- [module `agent-surface::serve`](serve.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/serve.rs:5`](../../../../crates/agent-surface/src/serve.rs#L5)
- [module `agent-surface::views`](views.md) · approximate · 2 relations of parts inside · [`crates/agent-surface/src/views/llms.rs:13`](../../../../crates/agent-surface/src/views/llms.rs#L13)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__http["module http"]:::this
  crate__agent_surface__mcp["module mcp"]
  crate__agent_surface__rest["module rest"]
  crate__agent_surface__rpc["module rpc"]
  crate__agent_surface__serve["module serve"]
  crate__agent_surface__text["module text"]
  crate__agent_surface__views["module views"]
  crate__agent_surface__http -.-> crate__agent_surface__text
  crate__agent_surface__mcp -.-> crate__agent_surface__http
  crate__agent_surface__rest -.-> crate__agent_surface__http
  crate__agent_surface__rpc -.-> crate__agent_surface__http
  crate__agent_surface__serve -.-> crate__agent_surface__http
  crate__agent_surface__views -.-> crate__agent_surface__http
  classDef this stroke-width:3px
```
