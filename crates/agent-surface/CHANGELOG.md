---
type: Changelog
title: agent-surface changelog
description: Changes of the agent-surface crate, newest first.
tags: [rust, mcp, utcp, a2a, changelog]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-23T15:19:33+09:00" }
---

# Changelog

## 0.5.0 — 2026-12-23

No change; the version follows the workspace.

## 0.4.0 — 2026-12-23

No change; the version follows the workspace.

## 0.3.1 — 2026-12-22

No change; the version follows the workspace.

## 0.3.0 — 2026-12-22

No change; the version follows the workspace.

## 0.2.0 — 2026-12-22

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

### Fixed (review 19b)

- MCP reports come from the request that the dispatcher parsed: a repeated
  `method`, `params` or `name` key can no longer hide a call, and a notification
  (which runs nothing) gives no report. `Registry::target` reads the same parse and
  names no tool for a notification.
- `Request` and `Response` have a hand-written `Debug`: header names, query names and
  the body length of a request; the status, headers and body length of a response.
  No header value, query value or body is shown.
- An `IdOrSlug` route refuses a body or query with `id` or `slug` (400
  `invalid_request`, "… comes from the path").
- Every header value loses its control characters (`Response::header`), so a host
  challenge with CR or LF cannot split a response.
- Error messages repeat at most 100 characters of caller text (tool names, methods,
  paths, query values, origins, header values, versions, serde messages), then
  `… [cut]`.
- `Mcp-Method` and `Mcp-Name` must match the body whenever they are present, also in
  the legacy era; a request with two `MCP-Protocol-Version`, `Mcp-Method` or
  `Mcp-Name` headers is a 400 `-32020`.
- `llms.txt` single-quotes every shell word of its `curl` and `claude mcp add` lines
  and percent-encodes path values (unreserved characters stay).
- `testkit::check` also compares the output schema of OpenAPI, MCP and UTCP with the
  registry, and the UTCP method and URL with the REST binding.

### Fixed (review 19c)

- The OpenAPI and UTCP body of an `IdOrSlug` route has neither `id` nor `slug`, also
  when the input requires one; the `llms.txt` example takes the `id` or `slug` of the
  example into the path only. One internal rule serves the views, the router and
  `testkit`.
- `testkit::check` sends the `curl` line of `llms.txt` through the router: it must
  give back the example input.
- `testkit::check` refuses a `TokenHelp::variable` that is not a shell variable name
  when a tool needs a token.

### Documented (review 19b)

- `Request::origin` must be the configured public origin, never one from `Host`: the
  DNS-rebinding rule holds only then. README step 3, "What the host must do itself"
  and the `mcp` module doc say so.
- README step 4 uses `api-tokens` and `rate-limit`; `tests/readme_host` runs it.
- Batches stay refused on 2025-03-26 (a "Risk you accept"); the client name of a
  report is untrusted text; a cache in front of the documents keys on the host.

### Changed from the source copies

- The tool list, the service texts and the paths come from the registry, not from
  constants of one product. `Scope::Public/Write` is `Access::Public/Token`.
- The crate does no token lookup and no rate limiting; OAuth stays in the product.
- The UTCP header is `X-Agent-Surface: utcp` (it was named after the product).
- Removed: zip answers (`RestOutput::Zip`) and non-tool routes in OpenAPI
  (`EXTRA_ROUTES`); the host serves them before `Registry::handle`.
