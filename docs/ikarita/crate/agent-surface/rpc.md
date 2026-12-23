---
type: Part
title: "module agent-surface::rpc"
description: "JSON-RPC 2.0 over one HTTP POST, as the MCP and A2A endpoints share it: the error codes, the error and success bodies, the parse of one message, the browser origin rule with its CORS headers, and the answers to a refusal of the host or to a body that is too large."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-surface`](../agent-surface.md) › module `agent-surface::rpc`

# module `agent-surface::rpc`

- Kind: module
- Code: [`crates/agent-surface/src/rpc/mod.rs`](../../../../crates/agent-surface/src/rpc/mod.rs)

## What it does

> JSON-RPC 2.0 over one HTTP POST, as the MCP and A2A endpoints share it:
> the error codes, the error and success bodies, the parse of one message,
> the browser origin rule with its CORS headers, and the answers to a
> refusal of the host or to a body that is too large.

## Entry points and pages

None.

## Uses

- [module `agent-surface::http`](http.md) · approximate · `use` line, path in the code, and 2 relations of parts inside · [`crates/agent-surface/src/rpc/mod.rs:14`](../../../../crates/agent-surface/src/rpc/mod.rs#L14)
- [module `agent-surface::text`](text.md) · approximate · 2 relations of parts inside · [`crates/agent-surface/src/rpc/browser.rs:12`](../../../../crates/agent-surface/src/rpc/browser.rs#L12)

## Used by

- [module `agent-surface::a2a`](a2a.md) · approximate · `use` line, path in the code, and 7 relations of parts inside · [`crates/agent-surface/src/a2a/mod.rs:41`](../../../../crates/agent-surface/src/a2a/mod.rs#L41)
- [module `agent-surface::mcp`](mcp.md) · approximate · path in the code, and 4 relations of parts inside · [`crates/agent-surface/src/mcp/mod.rs:199`](../../../../crates/agent-surface/src/mcp/mod.rs#L199)
- [module `agent-surface::testkit`](testkit.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/testkit/a2a.rs:14`](../../../../crates/agent-surface/src/testkit/a2a.rs#L14)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface__a2a["module a2a"]
  crate__agent_surface__http["module http"]
  crate__agent_surface__mcp["module mcp"]
  crate__agent_surface__rpc["module rpc"]:::this
  crate__agent_surface__testkit["module testkit"]
  crate__agent_surface__text["module text"]
  crate__agent_surface__a2a -.-> crate__agent_surface__rpc
  crate__agent_surface__mcp -.-> crate__agent_surface__rpc
  crate__agent_surface__rpc -.-> crate__agent_surface__http
  crate__agent_surface__rpc -.-> crate__agent_surface__text
  crate__agent_surface__testkit -.-> crate__agent_surface__rpc
  classDef this stroke-width:3px
```

## Inside

This part has 3 parts inside, 5 related parts outside and 11 relations.

```mermaid
flowchart TB
  crate__agent_surface__a2a["module a2a"]:::outside
  crate__agent_surface__http["module http"]:::outside
  crate__agent_surface__mcp["module mcp"]:::outside
  crate__agent_surface__testkit["module testkit"]:::outside
  crate__agent_surface__text["module text"]:::outside
  subgraph crate__agent_surface__rpc ["module rpc"]
    crate__agent_surface__rpc__browser["module browser"]
    crate__agent_surface__rpc__envelope["module envelope"]
    crate__agent_surface__rpc__refusal["module refusal"]
  end
  crate__agent_surface__a2a -.-> crate__agent_surface__rpc__browser
  crate__agent_surface__a2a -.-> crate__agent_surface__rpc__envelope
  crate__agent_surface__a2a -.-> crate__agent_surface__rpc__refusal
  crate__agent_surface__mcp -.-> crate__agent_surface__rpc__browser
  crate__agent_surface__mcp -.-> crate__agent_surface__rpc__envelope
  crate__agent_surface__mcp -.-> crate__agent_surface__rpc__refusal
  crate__agent_surface__rpc__browser -.-> crate__agent_surface__http
  crate__agent_surface__rpc__browser -.-> crate__agent_surface__text
  crate__agent_surface__rpc__envelope -.-> crate__agent_surface__text
  crate__agent_surface__rpc__refusal -.-> crate__agent_surface__http
  crate__agent_surface__testkit -.-> crate__agent_surface__rpc__envelope
  classDef outside stroke-dasharray:4 3
```

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `agent-surface::rpc::browser`](rpc/browser.md) · The browser side of a JSON-RPC endpoint: the origin rule against DNS rebinding, the CORS headers of an answer and the CORS preflight. · uses 2, used by 2
- [module `agent-surface::rpc::envelope`](rpc/envelope.md) · The JSON-RPC message of one POST, parsed once. · uses 1, used by 3
- [module `agent-surface::rpc::refusal`](rpc/refusal.md) · The JSON-RPC answers that come before any method runs: a body that is too large (413), a rate limit of the host (429 with `Retry-After`), and the host's refusal of the caller (401 with its challenge, or 403). · uses 1, used by 2
