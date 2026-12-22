---
type: Ticket
title: "15 — agent-surface: one tool registry, every agent interface"
description: A crate where each tool is defined once, with REST, OpenAPI, MCP, UTCP, A2A card and llms.txt generated from it.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["05"]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-22T09:51:50+09:00" }
---

# 15 — agent-surface: one tool registry, every agent interface

Part of [the map](../map.md).

Three private projects each hold a copy of this code. Lift the most recent copy; do not write a new one. Take from the older copy only what the recent one lost.

## Scope

- `Tool<B>` and `ToolDef<B>`: name, title, agent description, typed input and output (serde and schemars), REST binding, effects, tags, example, handler. `B` is the backend of the product (a `dyn` trait of the product). The crate names no product type.
- `Registry<B>`: the list of tools and a `Service` value (name, title, version, instructions, documentation links, how to get a token). The origin comes with each request.
- Views, each a pure function of the registry: REST dispatch (path and query parameters, JSON body, the `success` envelope), OpenAPI 3.1, MCP tool definitions, UTCP 1.0 manual, A2A 1.0 card, `llms.txt`.
- MCP over stateless Streamable HTTP: revisions 2026-07-28, 2025-11-25, 2025-06-18 and 2025-03-26; header rules; browser origin rule against DNS rebinding with an allowlist; body limit; notifications; 405 for `GET` and `DELETE`; tool failures as `isError`.
- Requests and responses are plain structs of the crate. No `worker`, no HTTP client, no clock.
- Access: a tool is `Public` or needs a token. The host resolves the caller before dispatch and gives the crate a result: allowed, refused with 401 and a challenge header, 403, or 429 with `Retry-After`. The crate writes the correct answer for REST and for MCP. It does no token lookup and counts nothing. OAuth stays out.
- A report for each call (tool or `initialize`, interface, outcome code, client name), without arguments or addresses, so a host can write usage metrics.
- `testkit` feature: one function that checks any registry for drift between the views, unique names and paths, valid examples and self-contained schemas.

## Done when

- [ ] The protocol tests of the source copies are ported and pass on a small neutral registry
- [ ] A drift test fails when one view leaves out a tool (shown by a mutation)
- [ ] The answers are checked against the published MCP, UTCP and A2A schemas or official SDK types, not only against our own reading
- [ ] The README says what each of the three existing kinds of consumer must do to move: a public Worker, a Worker with write tools behind a token, a command line
- [ ] Every gate of the map passes (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs on every public item)
- [ ] README with numbered steps for a Worker with D1, "What the host must do itself" and "Risks you accept"; CHANGELOG; the crate is in the CI list for wasm32, in the root README and in `crates/PROVENANCE.md`
- [ ] `## Outcome` written: what was built, what was measured, what stays open
