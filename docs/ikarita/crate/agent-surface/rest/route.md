---
type: Part
title: "module agent-surface::rest::route"
description: "REST routing over the registry: match a method and path to a tool and build the tool's input JSON from path parameters, query and body."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::rest`](../rest.md) › module `agent-surface::rest::route`

# module `agent-surface::rest::route`

- Kind: module
- Code: [`crates/agent-surface/src/rest/route.rs`](../../../../../crates/agent-surface/src/rest/route.rs)

## What it does

> REST routing over the registry: match a method and path to a tool and
> build the tool's input JSON from path parameters, query and body.

## Entry points and pages

None.

## Uses

- [module `agent-surface::binding`](../binding.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/rest/route.rs:7`](../../../../../crates/agent-surface/src/rest/route.rs#L7)
- [module `agent-surface::error`](../error.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/rest/route.rs:8`](../../../../../crates/agent-surface/src/rest/route.rs#L8)
- [module `agent-surface::http`](../http.md) · approximate · `use` line · [`crates/agent-surface/src/rest/route.rs:9`](../../../../../crates/agent-surface/src/rest/route.rs#L9)
- [module `agent-surface::text`](../text.md) · approximate · `use` line · [`crates/agent-surface/src/rest/route.rs:10`](../../../../../crates/agent-surface/src/rest/route.rs#L10)
- [module `agent-surface::tool`](../tool.md) · approximate · `use` line · [`crates/agent-surface/src/rest/route.rs:11`](../../../../../crates/agent-surface/src/rest/route.rs#L11)

## Used by

- [module `agent-surface::rest::client`](client.md) · approximate · `use` line · [`crates/agent-surface/src/rest/client.rs:8`](../../../../../crates/agent-surface/src/rest/client.rs#L8)
- [module `agent-surface::serve`](../serve.md) · approximate · `use` line · [`crates/agent-surface/src/serve.rs:7`](../../../../../crates/agent-surface/src/serve.rs#L7)
- [module `agent-surface::testkit`](../testkit.md) · approximate · 2 relations of parts inside · [`crates/agent-surface/src/testkit/llms.rs:7`](../../../../../crates/agent-surface/src/testkit/llms.rs#L7)

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__binding["module binding"]:::outside
  crate__agent_surface__error["module error"]:::outside
  crate__agent_surface__http["module http"]:::outside
  crate__agent_surface__rest__client["module client"]
  crate__agent_surface__rest__route["module route"]:::this
  crate__agent_surface__serve["module serve"]:::outside
  crate__agent_surface__testkit["module testkit"]:::outside
  crate__agent_surface__text["module text"]:::outside
  crate__agent_surface__tool["module tool"]:::outside
  crate__agent_surface__rest__client -.-> crate__agent_surface__rest__route
  crate__agent_surface__rest__route -.-> crate__agent_surface__binding
  crate__agent_surface__rest__route -.-> crate__agent_surface__error
  crate__agent_surface__rest__route -.-> crate__agent_surface__http
  crate__agent_surface__rest__route -.-> crate__agent_surface__text
  crate__agent_surface__rest__route -.-> crate__agent_surface__tool
  crate__agent_surface__serve -.-> crate__agent_surface__rest__route
  crate__agent_surface__testkit -.-> crate__agent_surface__rest__route
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
