---
type: Part
title: "module agent-surface::mcp"
description: "A stateless MCP server over Streamable HTTP, a thin adapter over the registry."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-surface`](../agent-surface.md) › module `agent-surface::mcp`

# module `agent-surface::mcp`

- Kind: module
- Code: [`crates/agent-surface/src/mcp/mod.rs`](../../../../crates/agent-surface/src/mcp/mod.rs)

## What it does

> A stateless MCP server over Streamable HTTP, a thin adapter over the
> registry.
>
> Dual-era, as MCP 2026-07-28 allows:
> - **Modern** (2026-07-28): every request carries
>   `params._meta["io.modelcontextprotocol/protocolVersion"]` and the
>   `MCP-Protocol-Version`, `Mcp-Method` and (for `tools/call`) `Mcp-Name`
>   headers, which must match the body. Results carry `resultType`.
> - **Legacy** (2025-11-25, 2025-06-18, 2025-03-26): `initialize`, then
>   plain requests. No session is minted (`Mcp-Session-Id` is ignored).
>
> `Mcp-Method` and `Mcp-Name` must match the body whenever they are present,
> in both eras, and each MCP header may appear once.
>
> One JSON-RPC message per POST, answered with one JSON object (no SSE);
> notifications get 202 and run nothing. Batches are refused (400,
> `-32600`), although 2025-03-26 says that a server MUST receive them: a
> batch would let one request that the host counted and checked run many
> calls. `GET` and `DELETE` get 405.
>
> A browser `Origin` must be the own origin ([`Request::origin`]), a
> loopback origin or in the allowlist, else 403 ([`crate::rpc::browser`]). This defence against DNS
> rebinding holds only when `Request::origin` is the configured public
> origin of the service: an origin built from the `Host` header is the
> attacker's own origin in a rebinding attack.

## Entry points and pages

None.

## Uses

- [module `agent-surface::binding`](binding.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/mcp/methods.rs:11`](../../../../crates/agent-surface/src/mcp/methods.rs#L11)
- [module `agent-surface::http`](http.md) · approximate · `use` line, path in the code, and 3 relations of parts inside · [`crates/agent-surface/src/mcp/mod.rs:39`](../../../../crates/agent-surface/src/mcp/mod.rs#L39)
- [module `agent-surface::registry`](registry.md) · approximate · `use` line, and 2 relations of parts inside · [`crates/agent-surface/src/mcp/mod.rs:40`](../../../../crates/agent-surface/src/mcp/mod.rs#L40)
- [module `agent-surface::rpc`](rpc.md) · approximate · path in the code, and 4 relations of parts inside · [`crates/agent-surface/src/mcp/mod.rs:199`](../../../../crates/agent-surface/src/mcp/mod.rs#L199)
- [module `agent-surface::text`](text.md) · approximate · 3 relations of parts inside · [`crates/agent-surface/src/mcp/era.rs:11`](../../../../crates/agent-surface/src/mcp/era.rs#L11)
- [module `agent-surface::tool`](tool.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/mcp/methods.rs:15`](../../../../crates/agent-surface/src/mcp/methods.rs#L15)
- [module `agent-surface::views`](views.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/mcp/methods.rs:130`](../../../../crates/agent-surface/src/mcp/methods.rs#L130)

Indirect: 4 more parts, through the parts above.

## Used by

- [module `agent-surface::serve`](serve.md) · approximate · path in the code · [`crates/agent-surface/src/serve.rs:19`](../../../../crates/agent-surface/src/serve.rs#L19)
- [module `agent-surface::views`](views.md) · approximate · 2 relations of parts inside · [`crates/agent-surface/src/views/card.rs:15`](../../../../crates/agent-surface/src/views/card.rs#L15)

Indirect: 1 more part, through the parts above.

## Neighbours

This part has too many neighbours for a picture on this page. Run `ikarita open` to see them in the interactive page.

## Inside

This part has 4 parts inside, 7 related parts outside and 15 relations.

The picture is too large for this page. Run `ikarita open` to see it in the interactive page.

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `agent-surface::mcp::era`](mcp/era.md) · Which protocol generation a request follows, and the rules for the `MCP-Protocol-Version`, `Mcp-Method` and `Mcp-Name` headers: required in 2026-07-28, checked against the body whenever they are present. · uses 3, used by 0
- [module `agent-surface::mcp::usage`](mcp/usage.md) · What an MCP request puts in the usage report: the call (a registry tool, `initialize` or `unknown`) and the client name. · uses 2, used by 0

### Row 2

- [module `agent-surface::mcp::methods`](mcp/methods.md) · The MCP methods: `initialize` (legacy), `server/discover`, `ping`, `tools/list` and `tools/call`. · uses 7, used by 1
- [module `agent-surface::mcp::rpc`](mcp/rpc.md) · The MCP rules for a JSON-RPC error: the two codes of MCP 2026-07-28, the outcome code of the usage report, and the HTTP status that each era wants. · uses 3, used by 2
