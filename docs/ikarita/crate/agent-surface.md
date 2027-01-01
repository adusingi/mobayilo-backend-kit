---
type: Part
title: "crate agent-surface"
description: "One tool registry, every agent interface: REST dispatch, OpenAPI 3.1, MCP over stateless Streamable HTTP, a UTCP 1.0 manual, an A2A 1.0 agent card and llms.txt, all generated from the same tool definitions."
x-ikarita-format: "1"
---

[Map](../README.md) › crate `agent-surface`

# crate `agent-surface`

- Kind: crate
- Output: library
- Code: [`crates/agent-surface/src/lib.rs`](../../../crates/agent-surface/src/lib.rs)

## What it does

The `description` in `Cargo.toml`: One tool registry, every agent interface: REST dispatch, OpenAPI 3.1, MCP over stateless Streamable HTTP, a UTCP 1.0 manual, an A2A 1.0 agent card and llms.txt, all generated from the same tool definitions.

The doc comment:

> One tool registry, every agent interface.
>
> A product defines each tool once, as a type that implements [`Tool`]:
> name, title, agent description, typed input and output (serde and
> `schemars`), REST binding, access, effects, tags, an example and a
> handler on the product's backend `B` (usually a `dyn` trait of the
> product). [`ToolDef::of`] erases the types, and a [`Registry`] holds the
> list with the [`Service`] that it belongs to.
>
> Every interface is a pure function of the registry and of the origin
> that the host gives with the request ([`Request::origin`]):
>
> - REST dispatch: path and query parameters or a JSON body, the
>   `success` envelope ([`Registry::handle`]).
> - OpenAPI 3.1 ([`Registry::openapi`]).
> - MCP over stateless Streamable HTTP, revisions [`mcp::PROTOCOL_VERSIONS`]
>   ([`Registry::handle`], [`Registry::mcp_tools`]).
> - A UTCP 1.0 manual ([`Registry::utcp_manual`]).
> - A2A 1.0 over JSON-RPC: a message names a tool, the answer is a
>   finished task ([`Registry::handle`]), and the agent card that lists
>   the endpoint ([`Registry::agent_card`]).
> - `llms.txt` ([`Registry::llms_txt`]).
>
> The crate does no I/O: no HTTP client, no runtime, no clock. The host
> copies its request into [`Request`], decides about the caller
> ([`Admission`]), calls [`Registry::handle`] and sends the [`Response`] of
> the [`Answer`]; the [`Report`] of the answer feeds its usage metrics.

## Entry points and pages

None.

## Uses

None.

## Used by

- [crate `agent-cli`](agent-cli.md) · exact · Cargo dependency, `use` line, and 5 relations of parts inside · [`crates/agent-cli/Cargo.toml:14`](../../../crates/agent-cli/Cargo.toml#L14)
- [crate `worker-host`](worker-host.md) · exact · Cargo dependency, and 2 relations of parts inside · [`crates/worker-host/Cargo.toml:17`](../../../crates/worker-host/Cargo.toml#L17)

## Neighbours

```mermaid
flowchart TB
  crate__agent_cli("crate agent-cli · library")
  crate__agent_surface("crate agent-surface · library"):::this
  crate__worker_host("crate worker-host · library")
  crate__agent_cli --> crate__agent_surface
  crate__worker_host --> crate__agent_surface
  classDef this stroke-width:3px
```

## Inside

This part has 14 parts inside, 1 related part outside and 52 relations.

The picture is too large for this page. Run `ikarita open` to see it in the interactive page.

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `agent-surface::serve`](agent-surface/serve.md) · The one entry point of a host: `Registry::handle` answers every path of the agent surface, and `Registry::target` says which tool a request calls, so that the host can decide about the caller first. · uses 6, used by 0
- [module `agent-surface::testkit`](agent-surface/testkit.md) · A check of any registry, for the product's own tests (feature `testkit`). · uses 7, used by 0

### Row 2

- [module `agent-surface::mcp`](agent-surface/mcp.md) · A stateless MCP server over Streamable HTTP, a thin adapter over the registry. · uses 7, used by 2
- [module `agent-surface::views`](agent-surface/views.md) · The views of the registry besides REST dispatch: the OpenAPI document, the MCP tool definitions, the UTCP manual, the A2A agent card and `llms.txt`. · uses 10, used by 2

### Row 3

- [module `agent-surface::a2a`](agent-surface/a2a.md) · An A2A 1.0 server over the JSON-RPC binding, a thin adapter over the registry: a message names a tool and its input, and the answer is a finished task with the result. · uses 7, used by 3
- [module `agent-surface::registry`](agent-surface/registry.md) · The `Registry`: the tools of a product and the `Service` that they belong to. · uses 1, used by 6
- [module `agent-surface::rest`](agent-surface/rest.md) · The REST view of the registry: every route is a tool, every answer is the envelope `{ "success": true, "data": … }` or `{ "success": false, "error": { "code", "message" } }`. · uses 6, used by 4
- [module `agent-surface::rpc`](agent-surface/rpc.md) · JSON-RPC 2.0 over one HTTP POST, as the MCP and A2A endpoints share it: the error codes, the error and success bodies, the parse of one message, the browser origin rule with its CORS headers, and the answers to a refusal of the host or to a body that is too large. · uses 2, used by 3

### Row 4

- [module `agent-surface::binding`](agent-surface/binding.md) · The plain data of a tool besides its types: who may call it, what it does to the world, and how the REST API exposes it. · uses 0, used by 6
- [module `agent-surface::error`](agent-surface/error.md) · The one error a tool call returns, whatever the interface. · uses 0, used by 4
- [module `agent-surface::http`](agent-surface/http.md) · The plain request and response structs of the crate, the host's access decision and the usage report. · uses 1, used by 6
- [module `agent-surface::schema`](agent-surface/schema.md) · JSON Schema generation rules for every agent-facing schema. · uses 0, used by 2
- [module `agent-surface::text`](agent-surface/text.md) · Text from the host, the registry or the caller, made safe for the place where it goes: a header value, an error message, a URL path segment or a shell word. · uses 0, used by 7
- [module `agent-surface::tool`](agent-surface/tool.md) · The `Tool` trait and its type-erased form, `ToolDef`. · uses 4, used by 7
