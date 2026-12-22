---
type: Ticket
title: "15 — agent-surface: one tool registry, every agent interface"
description: A crate where each tool is defined once, with REST, OpenAPI, MCP, UTCP, A2A card and llms.txt generated from it.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["05"]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-22T10:26:08+09:00" }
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

- [x] The protocol tests of the source copies are ported and pass on a small neutral registry
- [x] A drift test fails when one view leaves out a tool (shown by a mutation)
- [x] The answers are checked against the published MCP, UTCP and A2A schemas or official SDK types, not only against our own reading
- [x] The README says what each of the three existing kinds of consumer must do to move: a public Worker, a Worker with write tools behind a token, a command line
- [x] Every gate of the map passes (fmt, clippy native all-features and wasm32, tests, audit, deny, files under 300 lines, docs on every public item)
- [x] README with numbered steps for a Worker with D1, "What the host must do itself" and "Risks you accept"; CHANGELOG; the crate is in the CI list for wasm32, in the root README and in `crates/PROVENANCE.md`
- [x] `## Outcome` written: what was built, what was measured, what stays open

## Outcome

Built `crates/agent-surface`, lifted from the most recent copy (sources and commits in
`crates/PROVENANCE.md`) and made generic: `Tool<B>`, `ToolDef<B>`, `Registry<B>` with a
`Service`; views REST, OpenAPI 3.1, MCP tool definitions, UTCP 1.0, A2A 1.0 card,
`llms.txt`; MCP stateless Streamable HTTP in four revisions; `Admission` for the host's
decision (anonymous, allowed, 401 with challenge, 403, 429 with `Retry-After`);
`Registry::target`; a `Report` per tool call and `initialize` (client name taken from
the older copy); `testkit::check`.

Measured:

- 36 crate tests (protocol tests of the source copies on a six-tool neutral registry,
  drift, reports; 5 mutation tests of the checker). 285 tests in the workspace pass.
- Mutations of the code: 15 behaviours (origin rule, `Mcp-Name` rule, 405, 202,
  token rule in REST and MCP, CORS on token tools, body limit, batches, legacy status,
  rate limit, report client, a UTCP view without the last tool) each make a test fail.
- Conformance (`crates/agent-surface/conformance/`, by hand, server on port 8794): 27 MCP
  answers valid against the official `schema.json` of 2026-07-28, 2025-11-25, 2025-06-18
  and 2025-03-26; the card valid against `a2a.json` and as the strict protobuf
  `AgentCard` of `a2a-sdk` 1.4.1; the manual a valid `UtcpManual` of `utcp` 1.2.0 with
  calls of all tool kinds; OpenAPI valid 3.1; the official MCP TypeScript client 2.6.0
  works in `auto`, `legacy` and pinned 2026-07-28, with and without a token.
- Size and time (local): 597 KB raw, 195 KB gzip of Wasm for a cdylib with the test
  registry; native 4.6–5.3 µs per tool call, 46–64 µs per discovery document.

Open:

- CPU time on a deployed Worker; the conformance scripts are not in CI.
- The A2A JSON Schema is the current `latest` copy (the v1.0.0 copy does not bundle its
  references); the A2A protobuf and UTCP checks use SDK types, not a published schema
  (UTCP publishes none).
- The older MCP revisions 2025-06-18 and 2025-03-26 are checked against the schemas,
  not with an official client (the TypeScript client pins only modern revisions).
- No consumer moved yet; the README describes the move.

