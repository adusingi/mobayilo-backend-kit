---
type: Changelog
title: agent-surface changelog
description: Changes of the agent-surface crate, newest first.
tags: [rust, mcp, utcp, a2a, changelog]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T19:21:52+09:00" }
---

# Changelog

## 0.7.0 — 2027-01-01

Breaking:

- `Interface` has a new variant, `Cli` (`"cli"`): a REST call with the header
  `X-Agent-Surface: cli`. A `match` without a wildcard arm does not compile until it
  adds it.

Changed (review 31):

- `/mcp` and `/a2a` answer 401 or 403 to a caller that the host refused, also when the body is
  empty or not valid. Before, an empty body gave a parse error. So a host can leave out the body
  of a refused caller, as it already could for a 429. A valid message gets the same answer as
  before, with its id.

Added (ticket 27):

- `rest::client_request` and `rest::ClientRequest`: the REST request that calls a tool
  with an input, for a client that has the registry, such as a command line. A path value
  that is empty, `.` or `..` is refused, because an HTTP client would change the route.
  A `null` in a path or query field is no value, and is not sent as the text "null".
  An input that the router would read as another one is refused (review 31): `id` and `slug`
  together, the slug `42`, which is the id 42 in a path, and a field that a tool without a
  body does not have.

## 0.6.0 — 2026-12-23

Breaking:

- `Paths` has a new field, `a2a` (`/a2a` in `Paths::DEFAULT`). A struct literal that
  names every field does not compile until it adds it.
- `Interface` has a new variant, `A2a` (`"a2a"`). A `match` without a wildcard arm
  does not compile until it adds it.
- `Registry::handle` now answers `/a2a`. A host route at that path must move, or the
  host sets another `Paths::a2a`; the endpoint cannot be turned off.

Added (ticket 25, review 25):

- `/a2a`: A2A 1.0 over JSON-RPC 2.0. `SendMessage` with one data part
  `{ "skill", "input" }` calls the tool and answers a finished `Task`; the output is
  embedded byte for byte as in MCP and REST. A text message gets the skills and an
  example. Other methods answer the A2A error of a server that keeps no task;
  `ListTasks` checks its filters. A notification gets 202 with no body.
- The agent card lists `/a2a` in `supportedInterfaces` and has a fourth extension,
  `…/skill-call/v1`, with the input schema of each skill. Skill examples are data
  parts, ready to send. `llms.txt` has an A2A line and a `curl` example.
- `testkit::check` checks the A2A interface of the card, the extension schemas, each
  skill example and the A2A example of `llms.txt`. It also refuses a path of `Paths`
  that is used twice or that hides the REST route of a tool.
- Dependency `getrandom` (with `wasm_js` on wasm32) for task identifiers.

Changed:

- Numbers are parsed exactly (`serde_json` feature `float_roundtrip`, set by this crate).
  Before, some long decimals were read one unit in the last place off. At REST and MCP
  this changes only the text of an input error that repeats such a number: 0.5.0 wrote
  `9007199254740991.0` as `9007199254740990.0` in "invalid type: floating point …", and
  now writes it as sent. A tool with an `f64` field gets the exact value. The Wasm of
  the test registry grows by 64,502 bytes.
- The origin rule, CORS, the JSON-RPC envelope and the 401, 403, 413 and 429 answers
  of `/mcp` moved to a shared module. The answers of `/mcp` are unchanged.

Upgrade: see "Update a host from 0.5.0" in the README.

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
