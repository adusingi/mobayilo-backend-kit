---
type: Changelog
title: agent-surface changelog
description: Changes of the agent-surface crate, newest first.
tags: [rust, mcp, utcp, a2a, changelog]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T10:21:53+09:00" }
---

# Changelog

## Unreleased

First version (ticket 15), lifted from the most recent private copy of the agent
surface and made generic over the product backend.

### Added

- `Tool<B>`, `ToolDef<B>` and `Registry<B>` with a `Service`: one definition per tool.
- Views: REST dispatch with the `success` envelope, OpenAPI 3.1, MCP tool definitions,
  a UTCP 1.0 manual, an A2A 1.0 agent card and `llms.txt`.
- MCP over stateless Streamable HTTP: 2026-07-28 with the header rules, and 2025-11-25,
  2025-06-18 and 2025-03-26 after `initialize`; browser origin rule with an allowlist;
  64 KiB body limit; 202 for notifications; 405 for `GET` and `DELETE`; tool failures
  as `isError`.
- `Admission`: the host's decision (anonymous, allowed, 401 with a challenge, 403,
  429 with `Retry-After`) and `Registry::target` to decide per tool.
- `Report` for each tool call and MCP `initialize`: call, interface, outcome, client name.
- Feature `testkit`: `testkit::check` for drift, unique names and routes, valid
  examples and self-contained schemas.

### Changed from the source copies

- The tool list, the service texts and the paths come from the registry, not from
  constants of one product. `Scope::Public/Write` is `Access::Public/Token`.
- The crate does no token lookup and no rate limiting; OAuth stays in the product.
- The UTCP header is `X-Agent-Surface: utcp` (it was named after the product).
- Removed: zip answers (`RestOutput::Zip`) and non-tool routes in OpenAPI
  (`EXTRA_ROUTES`); the host serves them before `Registry::handle`.
