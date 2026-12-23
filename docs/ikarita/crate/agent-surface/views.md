---
type: Part
title: "module agent-surface::views"
description: "The views of the registry besides REST dispatch: the OpenAPI document, the MCP tool definitions, the UTCP manual, the A2A agent card and `llms.txt`."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-surface`](../agent-surface.md) › module `agent-surface::views`

# module `agent-surface::views`

- Kind: module
- Code: [`crates/agent-surface/src/views/mod.rs`](../../../../crates/agent-surface/src/views/mod.rs)

## What it does

> The views of the registry besides REST dispatch: the OpenAPI document,
> the MCP tool definitions, the UTCP manual, the A2A agent card and
> `llms.txt`. Each is a pure function of the registry and the origin that
> it is served on; none describes a tool by hand.

## Entry points and pages

None.

## Uses

- [module `agent-surface::a2a`](a2a.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/views/card.rs:13`](../../../../crates/agent-surface/src/views/card.rs#L13)
- [module `agent-surface::binding`](binding.md) · approximate · `use` line, path in the code, and 4 relations of parts inside · [`crates/agent-surface/src/views/mod.rs:20`](../../../../crates/agent-surface/src/views/mod.rs#L20)
- [module `agent-surface::error`](error.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/views/openapi.rs:9`](../../../../crates/agent-surface/src/views/openapi.rs#L9)
- [module `agent-surface::http`](http.md) · approximate · 2 relations of parts inside · [`crates/agent-surface/src/views/llms.rs:13`](../../../../crates/agent-surface/src/views/llms.rs#L13)
- [module `agent-surface::mcp`](mcp.md) · approximate · 2 relations of parts inside · [`crates/agent-surface/src/views/card.rs:15`](../../../../crates/agent-surface/src/views/card.rs#L15)
- [module `agent-surface::registry`](registry.md) · approximate · `use` line, and 4 relations of parts inside · [`crates/agent-surface/src/views/mod.rs:21`](../../../../crates/agent-surface/src/views/mod.rs#L21)
- [module `agent-surface::rest`](rest.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/views/llms.rs:16`](../../../../crates/agent-surface/src/views/llms.rs#L16)
- [module `agent-surface::schema`](schema.md) · approximate · 2 relations of parts inside · [`crates/agent-surface/src/views/openapi.rs:11`](../../../../crates/agent-surface/src/views/openapi.rs#L11)
- [module `agent-surface::text`](text.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/views/llms.rs:17`](../../../../crates/agent-surface/src/views/llms.rs#L17)
- [module `agent-surface::tool`](tool.md) · approximate · `use` line, and 4 relations of parts inside · [`crates/agent-surface/src/views/mod.rs:22`](../../../../crates/agent-surface/src/views/mod.rs#L22)

Indirect: 1 more part, through the parts above.

## Used by

- [module `agent-surface::mcp`](mcp.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/mcp/methods.rs:130`](../../../../crates/agent-surface/src/mcp/methods.rs#L130)
- [module `agent-surface::testkit`](testkit.md) · approximate · 2 relations of parts inside · [`crates/agent-surface/src/testkit/a2a.rs:16`](../../../../crates/agent-surface/src/testkit/a2a.rs#L16)

Indirect: 1 more part, through the parts above.

## Neighbours

This part has too many neighbours for a picture on this page. Run `ikarita open` to see them in the interactive page.

## Inside

This part has 4 parts inside, 10 related parts outside and 23 relations.

The picture is too large for this page. Run `ikarita open` to see it in the interactive page.

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `agent-surface::views::llms`](views/llms.md) · `llms.txt`: a plain-text guide for agents (llmstxt.org layout: H1, blockquote summary, details, H2 link lists), generated from the registry so that a new tool appears by itself. · uses 8, used by 0
- [module `agent-surface::views::openapi`](views/openapi.md) · The OpenAPI 3.1 document of the REST routes, generated from the registry. · uses 5, used by 0
- [module `agent-surface::views::utcp`](views/utcp.md) · The UTCP manual, UTCP 1.x as the python-utcp (utcp 1.2, utcp-http 1.1) and typescript-utcp clients read it. · uses 5, used by 0

### Row 2

- [module `agent-surface::views::card`](views/card.md) · The A2A agent card, A2A 1.0 (`a2a.proto`, JSON field names in lowerCamelCase). · uses 5, used by 1
