---
type: Review
title: "Fixes of review 31 (0.7.0)"
description: What was corrected for each finding of review 31 before 0.7.0 — the server side, with the commit and the test that fails without the correction; the command line side follows in the same file.
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T18:17:00+09:00" }
---

# Fixes of review 31

## Server side

The findings are in [review 31, server side](31-server.md). The CTO session decided each correction.
S2 is not in this table: it is corrected with the command line side. Every other finding was checked
in the code first, and each one was right. Each correction of code was undone one time, alone, in a
copy of the repository: a test failed for 16 of 16, and none was a compile error.

| Finding | Correction | Commit | Test that fails without it |
| --- | --- | --- | --- |
| S1 — 0.6.0 gives a limited token everything | One step in the README ("Update a database of 0.6.0") and in the CHANGELOG of `api-tokens`: what the old program does, no limited token before the old version has no more traffic, and revoke the limited tokens before a return. | `7b26716` | — (text) |
| S3 — a refused caller costs its body | `surface::request` takes the `Admission` and reads the body only for `Anonymous` and `Allowed`. `/mcp` and `/a2a` of `agent-surface` now answer the 401 or 403 also for an empty body; before, that was a parse error. MCP leaves out the id, A2A gives `null`. | `c0d4868`, `a5e68d5` | `a_refused_caller_hears_why_also_without_a_body` in `mcp_access` and `a2a_access`; e2e part `slow` |
| S4 — README lines that do not compile | The small blocks of `worker-host` and `agent-activity` are whole functions, marked in `examples/agent-worker`. The e2e part `steps` also runs them. A test counts the blocks, so that a new one cannot stay without a comparison. | `a5e68d5` | `the_readme_of_worker_host_shows_this_worker`, `the_readme_of_agent_activity_shows_this_code`, `every_block_of_rust_in_the_two_readmes_is_compared` |
| S5 — the interface is what the client says | "Risks you accept" of `agent-activity`, point 8. | `a5e68d5` | — (text) |
| S6 — a large call makes a record over REST only | "Risks you accept" of `agent-activity`, point 9. | `a5e68d5` | — (text) |
| S7 — the batch loses refused and failed calls | README of `agent-activity`: with the batch, call `keep` when the outcome is not `ok`. Not in the example: no tool of it uses the batch, and a change of a tool for this is not small. | `a5e68d5` | — (text) |
| S8 — no test for a first part of exactly the limit | The missing case. The code was correct. | `f93b194` | `a_larger_body_stops_after_the_chunk_that_passes_the_limit` |
| S9 — an origin with the default port | `Origin::new` refuses `:443` with `https`, `:80` with `http`, the port 0, and a zero in front of a port. `Error::OriginPort` says what is wrong. Hosts like `https://..` are still accepted: the finding asks only for the ports. | `a5e68d5` | `a_port_that_no_browser_sends_is_refused_with_its_own_error` |
| S10 — a name can be cut | The sentence in the README and the comment of `MAX_NAME_BYTES`. | `a5e68d5` | — (text) |
| S11 and "Simpler" — copies of the permission step | `Caller::answer` of `worker-host` does the step for REST, MCP and A2A; the product gives only `permission_of`. `examples/agent-worker` uses it and has no copy. The README of `api-tokens` sends a Worker there and keeps its block for other hosts. The README of `agent-surface` points to `admit_request` of `rate-limit` and keeps only the step from there to `Admission`; a test compares both texts. | `a5e68d5`, `7b26716` | `a_tool_with_no_answer_is_closed_for_every_token`, `a_token_runs_a_tool_only_with_its_permission`, `a_public_tool_needs_no_permission_and_no_token`; for the open default that the reviewer tried, `a_tool_that_nobody_named_has_no_permission` |
| N1 — `ORDER BY at` has no test | No change. The review says to keep the clause, and the index gives the same order, so no test can see it. | — | — |
| N2 — a 503 in the place of a 429 | `Bindings::failed` is only for a count that failed at a level that refuses then. | `a5e68d5` | e2e part `limits`: "a failed count is remembered only where it refuses" |
| N3 — `chrono` is unmaintained | No change, as the review says: it is no vulnerability and comes with `worker`. | — | — |
| N4 — a 400 that names a missing permission | The challenge is only on the 403, in `Caller::answer` and in the block of `api-tokens`. | `a5e68d5`, `7b26716` | `only_the_403_says_which_permission_is_missing` in `worker-host` and in `readme_host` |

### The proof of S3

`wrangler dev` cannot show this correction. It reads the whole body before it gives the answer of the
Worker, also for a route that reads nothing. So the slow body in the review was held by two things: the
Worker, as the review says, and `wrangler dev`. The e2e part `slow` runs the same build on the same
local runtime without `wrangler dev` (`scripts/bare.mjs`). A request promises 60,000 bytes, sends 100
and waits:

| Caller | Before | After |
| --- | --- | --- |
| Refused token, over REST, MCP and A2A | No answer in 4 seconds | 401 at once |
| Over the limit, over REST, MCP and A2A | No answer in 4 seconds | 429 at once |
| No token, within the limit (the control) | No answer in 4 seconds | No answer in 4 seconds: its body is read |

### What stays open on the server side

- How the edge of Cloudflare handles the rest of a body that the Worker did not read. Nothing ran on a
  deployed Worker.
- `/mcp` and `/a2a` give a refused caller no message id when the host is `worker-host`. The official MCP
  and A2A client programs did not run against this.
- No other agent has reviewed these corrections.
