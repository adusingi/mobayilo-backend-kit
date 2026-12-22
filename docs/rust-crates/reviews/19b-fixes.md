---
type: Review
title: "Fixes of review 19b: agent-surface"
description: What was changed for each finding of security review 19b (M1 to M4, L1 to L8, N2) in crates/agent-surface, with the tests that fail without each change, the gates and the conformance scripts that were run.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T11:05:00+09:00" }
---

# Fixes of review 19b

Review: [19b-agent-surface.md](19b-agent-surface.md). Ticket:
[19-review-v0-2-0.md](../tickets/19-review-v0-2-0.md). The decisions of the CTO session
are applied as given. Only `crates/agent-surface` changed (and `Cargo.lock` for its
dev-dependencies). Each test below failed before its change; the mutation tests of L8
were run by hand (mutate, `cargo test -p agent-surface`, restore).

## M1 — the report and the dispatcher

- New `mcp/envelope.rs`: the one parse of the JSON-RPC message (`Value`, so a repeated
  key counts once, with its last value). The dispatcher, the report
  (`usage::target(method, params)`) and `Registry::target` read this value. No second
  parse into a derived struct is left.
- A notification is `Message::Notification`: 202, nothing runs, no report, and
  `Registry::target` names no tool. Under `RateLimited` the body is parsed once, so the
  429 still reports the call.
- Tests: `tests/report.rs` `the_report_names_the_call_that_ran` (the three bodies of
  the review: `save_item` runs and is reported) and `a_notification_gives_no_report`
  (`Allowed` and `Unauthorized`).

## M2 — the origin

- Documentation only, as decided: README step 3 builds `origin` from a configured
  constant; "What the host must do itself", step 8, the doc of `Request::origin`, the
  `mcp` module doc and `Service` say that the DNS-rebinding rule holds only with a
  trusted origin. `examples/serve.rs` already uses a fixed origin. No test: the code
  is unchanged; `browser_origins_are_checked` covers a foreign origin.

## M3 — Debug

- `Request`: method, origin, path, `query_names` (a part without `=` is left out, as
  it can be a bare token), `header_names`, `body_len`. `Response`: status, headers,
  `body_len` (a tool output can hold a secret). `Answer` uses it.
- Other public types checked: `Report`, `Admission`, `Context`, `ToolDef`, `Registry`,
  `Service`, `ToolError`, `ErrorBody` hold no credential. `Route::Tool` shows decoded
  path values (the path is logged anyway). `Context` shows the backend through its
  own `Debug`.
- README "Log nothing secret" now says what each `Debug` shows.
- Tests: `tests/debug.rs` (an `Authorization`, `X-API-Key`, `Cookie`, a query token
  and a body; `{:?}` and `{:#?}`; a `Response` and an MCP `Answer`).

## M4 — IdOrSlug

- `rest/route.rs` `insert`: for `IdOrSlug`, an input that already has `id` or `slug`
  is a 400 `invalid_request` "id comes from the path; leave id and slug out of the
  body" (also when the value is equal). README "Rules that the views rely on" says it.
- Tests: `tests/rest_input.rs` with the review's `PATCH /api/v1/notes/{id}` tool: four
  refused bodies; `{"note":"x"}` gives `slug: hammer`; `testkit::check` passes.

## L1, L2 — shell lines

- `text::shell_word` (single quotes, `'` as `'\''`) for every word of the `curl` lines
  (URL, content type, body) and for the name and URL of `claude mcp add`.
  `text::path_segment` percent-encodes path values (RFC 3986 unreserved characters
  stay); `testkit` uses the same function. The token header stays
  `-H "Authorization: Bearer ${VAR}"`, so the shell reads the variable.
- README: a shared cache in front of the documents must key on the host.
- Tests: `tests/llms_shell.rs` gives each line to a real `sh` with `printf` in place of
  the program: a path and a body example with an apostrophe, spaces and
  `$(echo INJECTED)`, the token line with `CATALOG_TOKEN=tok`, and the origin
  `http://a$(touch${IFS}pwned)'x.example`. Unit tests in `src/text.rs`.

## L3 — header values

- `text::header_value` removes every control character (C0, DEL, C1, tab included).
  `Response::header` runs every value through it, so `Admission::Unauthorized`,
  `TokenHelp::challenge` and the echoed origin are covered. Documented on
  `Response::header`, `Admission::Unauthorized` and `TokenHelp::challenge`.
- Tests: `tests/header_values.rs` (REST and MCP, a host challenge and a `TokenHelp`
  challenge with CR, LF, NUL, DEL, U+0085 and tab).

## L4 — batches

- Kept: 2025-03-26 stays advertised and batches stay refused. The README protocol
  table, "Risks you accept" (6) and the `mcp` module doc say why. The existing test of
  the `-32600` answer stays.

## L5 — mirrored headers

- `mcp/era.rs`: a second `MCP-Protocol-Version`, `Mcp-Method` or `Mcp-Name` (any case)
  is a 400 `-32020` in every era. `Mcp-Method` and `Mcp-Name` (`params.name`, else
  `params.uri`) must match the body when present, also in the legacy era; they stay
  required only in 2026-07-28. Notifications skip the rules (N4).
- Tests: `tests/mcp_headers.rs` (the review's legacy and modern proofs, base64 form,
  `Mcp-Name` on `tools/list`; `save_item` never runs).
- The official TypeScript client 2.6.0 still works in `auto`, `legacy` and pinned
  2026-07-28 mode (conformance below).

## L6 — caller text in errors

- `text::cut`: 100 characters on a character boundary, then `… [cut]`. Used for the
  serde message of a tool input, the REST 404 path, an `Integer` value, the REST and
  MCP JSON parse errors, an unknown method, an unknown tool name, a refused origin, a
  header mismatch (both values) and an unsupported version (message and
  `data.requested`).
- Tests: `tests/error_text.rs` (each place; `日` checks the boundary) and unit tests.

## L7 — client name

- README step 7 "Metrics": untrusted text, bind it as a parameter, expect any number
  of values or keep a host allowlist. "Risks you accept" (7).

## L8 — tests and testkit

- New `testkit/outputs.rs`: the output schema in OpenAPI (200, and 201 for
  `JsonCreated`), MCP and UTCP against the registry, and the UTCP method and URL
  against the REST binding. README step 2 lists what `check` compares and what it
  does not.
- Tests that kill the mutations, each run: D03 and D04 (`testkit` unit tests
  `a_view_with_another_output_schema_fails` and the drift test), G17 and G29
  (`tests/rest_input.rs`), G27 (`every_mcp_answer_varies_on_origin`), G31
  (`target_names_no_tool_for_other_methods_or_notifications`), and
  `a_utcp_template_off_the_rest_binding_fails`.

## N2 — README step 4

- Step 4 shows `caller`: `from_headers`, `admit` with the parse result, then
  `Admitted` and `Denied` mapped to `Admission` (`Lookup` is an `Err` for a 503 of the
  host). `tests/readme_host` holds the code between markers, compiles it against
  `api-tokens` and `rate-limit` (dev-dependencies; the crate has none), and checks that
  the README block is equal. Cases, each through REST and MCP `tools/call` of
  `save_item`: anonymous, active key (and `X-API-Key`), revoked key, malformed key
  (never looked up), over the outer limit, over the token limit; and a store failure.

## Gates

All run on this branch, all pass: `cargo fmt --check`; `cargo clippy --workspace
--all-targets --all-features --locked -- -D warnings`; the wasm32 clippy command of
`ci.yml`; `cargo test --workspace --all-features --locked`; `cargo audit` and
`cargo deny check` (workspace and starter); the starter's `cargo fmt --check` and
wasm32 clippy. Conformance on port 8794 (server stopped after): `check.py` (27 MCP
answers valid for the four revisions, A2A, UTCP with real calls, OpenAPI) and
`mcp_sdk.mjs` (five runs, `OK`).

## Not verified

- A deployed Worker: the configured origin, the `worker` crate `Headers` with the
  cleaned values, and a real cache in front of the documents.
- The README step 4 code ran only against the fake store and counter, not against D1
  and the rate-limit binding.
- MCP clients other than the official TypeScript client; whether any client sends
  `Mcp-Name` on a method without a name.
