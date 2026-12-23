---
type: Review
title: "Fixes of review 25 (agent-surface, A2A)"
description: What was corrected for each finding of review 25 in agent-surface — the exact number parse, the testkit checks, the notification, the report code, the ListTasks filters and three guard tests — with the commit and the test that fails without the correction, a comparison of MCP and REST with v0.5.0, and the Wasm size and time per call.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-23T18:20:00+09:00" }
---

# Fixes of review 25

The findings are in [review 25](25-agent-surface-a2a.md). The CTO session decided each
correction. Nothing of `/a2a` was released, so its behaviour changed in place. Each new
guard was turned off once, alone, and a test failed (not a compile error); the file was
then restored with `git checkout`. 16 of 16 guards were killed.

| Finding | Correction | Commit | Test that fails without it |
| --- | --- | --- | --- |
| H1 — a large integral double becomes another integer | The crate enables `serde_json/float_roundtrip` in its own `Cargo.toml`, with a comment: a consumer gets the exact parse from the crate, not from the workspace. The rule for integral doubles (below 2^53) is unchanged. | `3d96abf` | `a2a_doubles`: `the_largest_exact_doubles_reach_the_tool_as_the_same_integer` (`9007199254740991.0`, `4503599627370497.0`, `1801503814106415.0` and their negatives), `many_integral_doubles_below_2_pow_53_reach_the_tool_unchanged` (4,000 values, xorshift with a fixed seed), `a_double_from_2_pow_53_is_refused_by_an_integer_field` (fails when the bound is `<=`) |
| M1 — testkit refuses an example with `1.0` | `testkit` compares the read input with the example after the same rule (`integral`). A wrong example is still found. | `3d96abf` | `a2a_doubles::testkit_accepts_a_whole_float_in_an_example` (`{"r":1.0}`); the wrong example: `a_skill_example_that_the_endpoint_reads_otherwise_fails` (unchanged, still green) |
| L1 — a host route at `/a2a` is taken over | README, "Update a host from 0.5.0": move the host route, or set another `Paths::a2a`; the endpoint cannot be turned off. CHANGELOG "Breaking". | `d71d94e` | — (text) |
| L2 — `testkit` accepts a path that hides a view | `testkit/paths.rs`: two equal paths of `Paths` (the API prefix included), and an endpoint or document path that matches the REST route of a tool (any method), are refused. | `a75bc22` | `testkit::tests_paths::a_path_used_twice_fails` (`a2a = "/mcp"`, `a2a` = the card path), `a_path_that_hides_a_tool_route_fails` (`a2a = "/api/v1/tags"`, `llms = "/api/v1/items/llms.txt"`) |
| L3 — two outcome codes for the same bad input | `Fail::Input`: input that does not fit the tool is `invalid_request` in the report, as at REST and MCP; the JSON-RPC code stays `-32602`. | `cf869e5` | `a2a_report::one_report_for_each_send_message_that_names_a_skill` |
| L4 — a notification gets a reply | A message without `id` runs nothing and gets 202 with no body, as at `/mcp`. The origin, size and rate limit rules still come first. Ticket, README and module text corrected. | `cf869e5`, `d71d94e` | `a2a_methods::the_envelope_is_one_json_rpc_request_with_an_id` (202, empty body, nothing saved; 403, 413 and 429 for a notification) |
| L5 — `ListTasks` does not check its filters | `a2a/list.rs`: `status` must be a name of `TaskState`; `historyLength` an integer of 0 or more; `pageToken` empty; `tenant`, `contextId` and `statusTimestampAfter` texts; `includeArtifacts` true or false. Each error is `-32602` with the field. Integers are ProtoJSON numbers: `10.0` is `10`. | `cf869e5` | `a2a_list_tasks::a_bad_filter_is_invalid_params_with_its_field` (12 cases), `a_page_size_of_a_protobuf_client_is_read_as_an_integer`, `valid_filters_give_an_empty_page` |
| L6 — three guards have no test | Tests only; the guards were there. | `cf869e5` | `a2a_message::a_text_part_holds_a_text`, `the_data_part_holds_a_skill_text_and_an_input_object` (the review's `[7, "plane", "Plane", []]`), `a2a_report::target_names_the_skill_of_the_message` (a body above 64 KiB) |
| L7 — the card is built on each request | README risk 10: the numbers of the review for 50 large tools, and `cache-control: public, max-age=3600` so that the host can cache the documents. | `d71d94e` | — (text) |
| L8 — the release number | CHANGELOG: "Unreleased (to be released as 0.6.0)" with "Breaking" for `Paths`, `Interface` and the path `/a2a`. No version bump. | `d71d94e` | — (text) |

## What the SDK clients send to `ListTasks`

Read in the installed packages, 2026-12-23. `a2a-sdk` 1.4.1 (Python) sends
`json_format.MessageToDict(request)`: `{"status": "TASK_STATE_WORKING", "pageSize": 10,
"historyLength": 2, "includeArtifacts": true}`, integers as JSON integers. Its protobuf
parser also accepts `10.0`, `"10"` and an enum number. `@a2a-js/sdk` 1.3.0 writes
`Math.round(pageSize)` and the enum name (an unknown value is `"UNRECOGNIZED"`, which is
now refused); its JSON-RPC transport for 1.0 has `listTasks`, the one for 0.3 throws.
The server accepts integral numbers (`10`, `10.0`) and refuses `"10"` and enum numbers:
no client sends them.

## MCP and REST against v0.5.0

The example servers of v0.5.0 (`git archive`) and of this branch, release builds, one
after the other on port 8794, got the same 318 requests: legacy and 2026-07-28
`tools/call` of three tools with 26 number texts each, REST `GET`, `PATCH` and `POST`
with the same numbers, `initialize`, `tools/list`, `ping`, unknown methods, the
documents (except the card and `llms.txt`), bad origins, broken bodies and a 70,000-byte
body. 276 answers were the same bytes (status, headers, body). The 42 others differ only
in the number that an input error repeats, and in `content-length`: six numbers that
0.5.0 parsed wrongly.

| Sent | 0.5.0 wrote | Now |
| --- | --- | --- |
| `9007199254740991.0` | `9007199254740990.0` | `9007199254740991.0` |
| `1801503814106415.0` (and the negative) | `1801503814106415.2` | `1801503814106415.0` |
| `8321597476894412.0` | `8321597476894413.0` | `8321597476894412.0` |
| `12345678901234567.0` | `1.2345678901234566e+16` | `1.2345678901234568e+16` (the nearest double) |
| `2.2250738585072011e-308` | `2.2250738585072014e-308` | `2.225073858507201e-308` |

## Size and time

Local, rustc 1.99.1, release with LTO, one codegen unit and `opt-level = 3`, all in one
run. A throwaway `cdylib` with the six-tool test registry and one `handle` call (path
and body chosen at run time), built for `wasm32-unknown-unknown` with no `wasm-opt`:

| Version | Raw | gzip -9 |
| --- | --- | --- |
| v0.5.0 | 620,499 | 201,563 |
| `2f85393` (A2A, before `float_roundtrip`) | 724,267 | 235,192 |
| this branch | 788,769 | 256,604 |

The note of 2026-12-22 (597 KB, 195 KB gzip) was taken with another harness, so only
the rows of this table compare.

Native time per call (best of 5 runs of 200,000 calls, release, v0.5.0 in brackets):
REST `get_item` 1.2 µs (1.0), MCP `tools/call` 1.9 µs (1.8), A2A `SendMessage` 7.7 µs.
Four 16-byte reads of `getrandom` alone take 3.1 µs on macOS (system calls); a Worker
uses `crypto.getRandomValues`. The card is 30 µs (16 in v0.5.0); the other documents did
not change (61–76 µs).

## Not verified

- A deployed Worker (CPU time, and `getrandom` at run time).
- A2A clients other than `a2a-sdk` 1.4.1 and `@a2a-js/sdk` 1.3.0.
- A second review of these fixes by a fresh agent.
