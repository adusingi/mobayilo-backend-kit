---
type: Part
title: "Node.js program crates/agent-surface/conformance"
description: "The official MCP TypeScript client against the example server of agent-surface."
x-ikarita-format: "1"
---

[Map](../README.md) › Node.js program `crates/agent-surface/conformance`

# Node.js program `crates/agent-surface/conformance`

- Kind: Node.js program
- Code: [`crates/agent-surface/conformance/package.json`](../../../crates/agent-surface/conformance/package.json)

## What it does

The `description` in `package.json`: The official MCP TypeScript client against the example server of agent-surface.

## Entry points and pages

None.

## Uses

None.

## Used by

None.

## Neighbours

None.

## Inside

This part has 1 part inside, 0 related parts outside and 0 relations.

```mermaid
flowchart TB
  subgraph js_app__crates_agent_T2dsurface_conformance ["Node.js program crates/agent-surface/conformance"]
    js_app__crates_agent_T2dsurface_conformance__mcp_Usdk_T2emjs["JavaScript file mcp_sdk.mjs"]
  end
```

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [JavaScript file `crates/agent-surface/conformance/mcp_sdk.mjs`](crates-agent~2dsurface-conformance/mcp_sdk~2emjs.md) · The official MCP TypeScript client (@modelcontextprotocol/client) against the example server: it negotiates every mode, lists the tools, calls a public tool, checks that a tool error is a result with isError, and that a token tool without a token is refused. · uses 0, used by 0
