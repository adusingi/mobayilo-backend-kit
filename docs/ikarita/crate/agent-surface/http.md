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

- [module `agent-surface::a2a`](a2a.md) · approximate · `use` line, path in the code, and 2 relations of parts inside · [`crates/agent-surface/src/a2a/mod.rs:40`](../../../../crates/agent-surface/src/a2a/mod.rs#L40)
- [module `agent-surface::mcp`](mcp.md) · approximate · `use` line, path in the code, and 3 relations of parts inside · [`crates/agent-surface/src/mcp/mod.rs:39`](../../../../crates/agent-surface/src/mcp/mod.rs#L39)
- [module `agent-surface::rest`](rest.md) · approximate · `use` line, path in the code, and 1 relation of a part inside · [`crates/agent-surface/src/rest/mod.rs:23`](../../../../crates/agent-surface/src/rest/mod.rs#L23)
- [module `agent-surface::rpc`](rpc.md) · approximate · `use` line, path in the code, and 2 relations of parts inside · [`crates/agent-surface/src/rpc/mod.rs:14`](../../../../crates/agent-surface/src/rpc/mod.rs#L14)
- [module `agent-surface::serve`](serve.md) · approximate · `use` line, path in the code · [`crates/agent-surface/src/serve.rs:5`](../../../../crates/agent-surface/src/serve.rs#L5)
- [module `agent-surface::views`](views.md) · approximate · 2 relations of parts inside · [`crates/agent-surface/src/views/llms.rs:13`](../../../../crates/agent-surface/src/views/llms.rs#L13)

Indirect: 2 more parts, through the parts above.

## Neighbours

This part has too many neighbours for a picture on this page. Run `ikarita open` to see them in the interactive page.
