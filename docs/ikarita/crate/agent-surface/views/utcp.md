---
type: Part
title: "module agent-surface::views::utcp"
description: "The UTCP manual, UTCP 1.x as the python-utcp (utcp 1.2, utcp-http 1.1) and typescript-utcp clients read it."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `agent-surface`](../../agent-surface.md) › [module `agent-surface::views`](../views.md) › module `agent-surface::views::utcp`

# module `agent-surface::views::utcp`

- Kind: module
- Code: [`crates/agent-surface/src/views/utcp.rs`](../../../../../crates/agent-surface/src/views/utcp.rs)

## What it does

> The UTCP manual, UTCP 1.x as the python-utcp (utcp 1.2, utcp-http 1.1)
> and typescript-utcp clients read it.
>
> Every tool's `tool_call_template` is `http` and points at its REST route
> on the origin that the manual was fetched from, so a UTCP agent calls the
> REST API directly:
>
> - `{name}` path segments are filled from the argument of the same name
>   (the clients substitute `{name}` in the URL and URL-encode it).
> - `GET` and `DELETE` tools: the other arguments are query parameters.
> - Body tools: the argument `body` (`body_field`) is the JSON body; its
>   schema is the tool's input without the path parameters.
> - Every call sends `X-Agent-Surface: utcp`, so that the usage report can
>   tell UTCP calls from other REST calls.
> - Token tools declare `api_key` auth in the `Authorization` header with
>   the value `Bearer ${VARIABLE}`: the client fills in its variable
>   ([`TokenHelp::variable`](crate::TokenHelp::variable); python-utcp
>   namespaces it by manual name). Public tools need no variable.
>
> `outputs` is the REST success envelope `{ "success": true, "data": … }`.
> The TypeScript client refuses unknown keys and `null` values, so the
> manual has only fields that both clients know and leaves out empty ones.

## Entry points and pages

None.

## Uses

- [module `agent-surface::binding`](../binding.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/views/utcp.rs:27`](../../../../../crates/agent-surface/src/views/utcp.rs#L27)
- [module `agent-surface::http`](../http.md) · approximate · `use` line · [`crates/agent-surface/src/views/utcp.rs:28`](../../../../../crates/agent-surface/src/views/utcp.rs#L28)
- [module `agent-surface::registry`](../registry.md) · approximate · `use` line · [`crates/agent-surface/src/views/utcp.rs:29`](../../../../../crates/agent-surface/src/views/utcp.rs#L29)
- [module `agent-surface::schema`](../schema.md) · approximate · `use` line · [`crates/agent-surface/src/views/utcp.rs:30`](../../../../../crates/agent-surface/src/views/utcp.rs#L30)
- [module `agent-surface::tool`](../tool.md) · approximate · `use` line · [`crates/agent-surface/src/views/utcp.rs:31`](../../../../../crates/agent-surface/src/views/utcp.rs#L31)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__binding["module binding"]:::outside
  crate__agent_surface__http["module http"]:::outside
  crate__agent_surface__registry["module registry"]:::outside
  crate__agent_surface__schema["module schema"]:::outside
  crate__agent_surface__tool["module tool"]:::outside
  crate__agent_surface__views__utcp["module utcp"]:::this
  crate__agent_surface__views__utcp -.-> crate__agent_surface__binding
  crate__agent_surface__views__utcp -.-> crate__agent_surface__http
  crate__agent_surface__views__utcp -.-> crate__agent_surface__registry
  crate__agent_surface__views__utcp -.-> crate__agent_surface__schema
  crate__agent_surface__views__utcp -.-> crate__agent_surface__tool
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
