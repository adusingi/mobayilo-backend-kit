---
type: Part
title: "module agent-surface::rest"
description: "The REST view of the registry: every route is a tool, every answer is the envelope `{ \"success\": true, \"data\": … }` or `{ \"success\": false, \"error\": { \"code\", \"message\" } }`."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-surface`](../agent-surface.md) › module `agent-surface::rest`

# module `agent-surface::rest`

- Kind: module
- Code: [`crates/agent-surface/src/rest/mod.rs`](../../../../crates/agent-surface/src/rest/mod.rs)

## What it does

> The REST view of the registry: every route is a tool, every answer is
> the envelope `{ "success": true, "data": … }` or
> `{ "success": false, "error": { "code", "message" } }`.
>
> A public tool's responses carry `Access-Control-Allow-Origin: *`; a token
> tool's responses carry no CORS header, so a page on another origin cannot
> read them.

## Entry points and pages

None.

## Uses

- [module `agent-surface::binding`](binding.md) · approximate · `use` line, path in the code, and 2 relations of parts inside · [`crates/agent-surface/src/rest/mod.rs:20`](../../../../crates/agent-surface/src/rest/mod.rs#L20)
- [module `agent-surface::error`](error.md) · approximate · `use` line, path in the code, and 2 relations of parts inside · [`crates/agent-surface/src/rest/mod.rs:21`](../../../../crates/agent-surface/src/rest/mod.rs#L21)
- [module `agent-surface::http`](http.md) · approximate · `use` line, path in the code, and 1 relation of a part inside · [`crates/agent-surface/src/rest/mod.rs:23`](../../../../crates/agent-surface/src/rest/mod.rs#L23)
- [module `agent-surface::registry`](registry.md) · approximate · `use` line · [`crates/agent-surface/src/rest/mod.rs:25`](../../../../crates/agent-surface/src/rest/mod.rs#L25)
- [module `agent-surface::text`](text.md) · approximate · `use` line, and 2 relations of parts inside · [`crates/agent-surface/src/rest/mod.rs:26`](../../../../crates/agent-surface/src/rest/mod.rs#L26)
- [module `agent-surface::tool`](tool.md) · approximate · 2 relations of parts inside · [`crates/agent-surface/src/rest/client.rs:10`](../../../../crates/agent-surface/src/rest/client.rs#L10)

Indirect: 1 more part, through the parts above.

## Used by

- [crate `agent-cli`](../agent-cli.md) · approximate · 1 relation of a part inside · [`crates/agent-cli/src/request.rs:3`](../../../../crates/agent-cli/src/request.rs#L3)
- [module `agent-surface::serve`](serve.md) · approximate · `use` line, path in the code, and 1 relation of a part inside · [`crates/agent-surface/src/serve.rs:7`](../../../../crates/agent-surface/src/serve.rs#L7)
- [module `agent-surface::testkit`](testkit.md) · approximate · 4 relations of parts inside · [`crates/agent-surface/src/testkit/llms.rs:7`](../../../../crates/agent-surface/src/testkit/llms.rs#L7)
- [module `agent-surface::views`](views.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/views/llms.rs:16`](../../../../crates/agent-surface/src/views/llms.rs#L16)

Indirect: 1 more part, through the parts above.

## Neighbours

This part has too many neighbours for a picture on this page. Run `ikarita open` to see them in the interactive page.

## Inside

This part has 2 parts inside, 7 related parts outside and 12 relations.

```mermaid
flowchart TB
  crate__agent_surface__binding["module binding"]:::outside
  crate__agent_surface__error["module error"]:::outside
  crate__agent_surface__http["module http"]:::outside
  crate__agent_surface__serve["module serve"]:::outside
  crate__agent_surface__testkit["module testkit"]:::outside
  crate__agent_surface__text["module text"]:::outside
  crate__agent_surface__tool["module tool"]:::outside
  subgraph crate__agent_surface__rest ["module rest"]
    crate__agent_surface__rest__client["module client"]
    crate__agent_surface__rest__route["module route"]
  end
  crate__agent_surface__rest__client -.-> crate__agent_surface__binding
  crate__agent_surface__rest__client -.-> crate__agent_surface__error
  crate__agent_surface__rest__client -.-> crate__agent_surface__rest__route
  crate__agent_surface__rest__client -.-> crate__agent_surface__text
  crate__agent_surface__rest__client -.-> crate__agent_surface__tool
  crate__agent_surface__rest__route -.-> crate__agent_surface__binding
  crate__agent_surface__rest__route -.-> crate__agent_surface__error
  crate__agent_surface__rest__route -.-> crate__agent_surface__http
  crate__agent_surface__rest__route -.-> crate__agent_surface__text
  crate__agent_surface__rest__route -.-> crate__agent_surface__tool
  crate__agent_surface__serve -.-> crate__agent_surface__rest__route
  crate__agent_surface__testkit -.-> crate__agent_surface__rest__route
  classDef outside stroke-dasharray:4 3
```

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `agent-surface::rest::client`](rest/client.md) · The REST request that carries a tool input: what a client sends, what `llms.txt` shows and what `testkit::check` puts through the router. · uses 5, used by 0

### Row 2

- [module `agent-surface::rest::route`](rest/route.md) · REST routing over the registry: match a method and path to a tool and build the tool's input JSON from path parameters, query and body. · uses 5, used by 3
