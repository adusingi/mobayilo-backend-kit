---
type: Ticket
title: "25 — agent-surface: tools callable by A2A messages"
description: One more view of the registry, at /a2a — an A2A 1.0 message names a tool and its input, and the answer is a finished task with the result; nothing is stored.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["15"]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-23T18:40:44+09:00" }
---

# 25 — agent-surface: tools callable by A2A messages

Part of [the map](../map.md). Request:
[issue #2](https://github.com/adusingi/mobayilo-backend-kit/issues/2). Follows
[ticket 15](15-agent-surface.md).

## Why

The agent card lists the tools as skills, but `supportedInterfaces` is empty: an A2A client
can read what the service does and cannot call it.

## What the standard says about naming a skill

Read on 2026-12-23: the [specification](https://github.com/a2aproject/A2A/blob/v1.0.1/docs/specification.md)
1.0.1 and its `a2a.proto`.

- **A2A 1.0 has no agreed form to name a skill in a message.** `SendMessageRequest`,
  `Message` and `Part` have no field for it, and `AgentSkill` has no input schema.
- The project closed its own request for a field
  ([#1989](https://github.com/a2aproject/A2A/issues/1989)) in favour of an extension
  ([#2396](https://github.com/a2aproject/A2A/issues/2396)). That extension gives each skill
  its own media type. It is a draft of one author, in a personal repository, with open
  questions about this same point.

So the form of issue #2 stays, declared in the card as a versioned extension of this
repository. When the project agrees on a form, the crate can accept it beside this one: a
part with another media type is refused today, so no accepted message changes its meaning.

## Scope

### The endpoint

- `Paths::a2a`, `/a2a` in `Paths::DEFAULT`. JSON-RPC 2.0 over `POST`, protocol version
  1.0 only. `Registry::handle` serves it and `Registry::target` names its tool.
- `Interface::A2a` (`a2a`) in the report. One report for each `SendMessage` that names a
  skill (`unknown` for a name that is not in the registry), none for other methods and for a
  message without a skill.
- The rules of `/mcp` hold, with the same code and not a copy: `Admission`, `Access`, the
  origin rule, 64 KiB, no batches, one parse for the dispatcher, the report and `target`. A
  JSON-RPC notification (no `id`) runs nothing and gets 202 with no body, as at `/mcp`
  (JSON-RPC 2.0, 4.1: the server must not reply; corrected after review 25, L4).
- `A2A-Version`: the header, else the query parameter of the same name. Only major and minor
  count (`1.0.1` is `1.0`). Absent or empty means 0.3, as the standard says. Everything
  except 1.0 is `-32009`, and the message names 1.0.

### The message

```json
{
  "messageId": "6f1d2c1e",
  "role": "ROLE_USER",
  "parts": [{ "data": { "skill": "translate_term", "input": { "term": "firewall" } } }]
}
```

- Exactly one data part, an object with `skill` (text) and `input` (an object; absent means
  `{}`). Another key in it is refused, so that an argument in the wrong place is an error and
  not a call without it. `mediaType`, when present, is `application/json`.
- Text parts beside the data part are context: they are not read, and the README says so. A
  `raw` or `url` part, or another media type, is `-32005`. Two data parts are `-32602`.
- `messageId`, `role` (`ROLE_USER`) and `parts` are required. Unknown fields of the
  message and the request are ignored, as the standard asks.
- `taskId` is `-32001`: there is no task to continue. A `contextId` of the client is given
  back unchanged. A push notification configuration in the request is `-32003`.

### The answer

- **A call gives a finished `Task`, not a `Message`.** The standard says that results belong
  in artifacts and not in messages (3.7), and only a task tells every client whether the call
  worked. The task is complete when it is sent and is never stored.
  - Success: `TASK_STATE_COMPLETED`, one artifact with one data part (`application/json`): the
    output of the tool, byte for byte the JSON of `structuredContent` in MCP.
  - An error of the tool: `TASK_STATE_FAILED`, with a status message that has the text and the
    data part `{ "error": { "code", "message" } }`, the error object of REST.
  - Input that does not fit the tool: `-32602` with a `google.rpc.BadRequest` detail.
- **A message with only text** gives a `Message` (a clarification, 3.7): the skills, and one
  complete example message. The skill is never guessed. An unknown skill is `-32602` with
  the names.
- The identifiers of the task, the context, the artifact and the message are 128 random bits
  each (`getrandom`, as in the other crates), made before the tool runs. No timestamp: the
  crate has no clock and the field is optional.
- `GetTask` and `CancelTask`: `-32001`, because no task is kept. `ListTasks`: an empty page.
  `SendStreamingMessage`, `SubscribeToTask`, `GetExtendedAgentCard`: `-32004`. The four push
  notification methods: `-32003`. These codes are the standard's (3.1, 3.3.4). An unknown
  method is `-32601`.
- HTTP status: 200 for a JSON-RPC result or error; 401 with `WWW-Authenticate`, 403, 413, 429
  with `Retry-After` and 405 as at `/mcp`. A2A errors carry a `google.rpc.ErrorInfo`.

### The card and the other views

- `supportedInterfaces`: one entry, `JSONRPC`, `1.0`, the URL of `/a2a`.
- A fourth optional extension, `skill-call/v1`: how to write the data part, and for each
  skill its input schema. The example of each skill is the data part, ready to send.
- `llms.txt` names the endpoint with one example. `testkit::check` covers the new view: the
  interface, the schemas and the examples of the card against the registry, and each example
  read by the code of the endpoint.

### Proof

- `conformance/check.py` calls the example server with the client of `a2a-sdk`: it finds the
  endpoint from the card alone, then a success, a tool error, invalid input, a text message,
  an unknown skill, a token skill without and with a token, `GetTask`, a wrong version. Each
  answer is also checked against `a2a.json`.
- README, CHANGELOG ("Unreleased") with the upgrade notes: `Paths` has a new field and
  `Interface` a new variant. A service that updates gets `/a2a` with the same rules, so its
  router must send that path to `Registry::handle`.
- A review by a fresh agent that did not write the code, then the corrections.

## Not in scope

Streaming, stored tasks, push notifications, gRPC and the REST binding of A2A, A2A 0.3, and a
skill chosen from free text.

## Done when

- [x] An A2A client that knows only the card calls a tool and gets its result
- [x] No message runs a token tool without `Admission::Allowed`
- [x] MCP and REST answers did not change
- [x] The review is done and its findings are corrected
- [x] The owner said yes to the release

## Outcome

Written by the worker on 2026-12-23. [Review 25](../reviews/25-agent-surface-a2a.md) by a
fresh agent found 1 High, 1 Medium and 8 Low; all are corrected, see
[the fixes](../reviews/25-fixes.md).

### What is there

- Three commits. The first moves the origin rule, CORS, the JSON-RPC envelope and the 401,
  403, 413 and 429 answers of `/mcp` to `src/rpc/` with no change of behaviour: the
  existing tests did not change, and a dump of 250 MCP answers (bodies, status, headers)
  was byte for byte the same before and after. The second adds `src/a2a/`, the card, the
  `llms.txt` line, `Interface::A2a`, `Paths::a2a` and the testkit checks. The third reads
  integral doubles as integers (see Deviations) and adds the A2A calls to `check.py`.
- The endpoint, the message, the answer and the card are as in Scope. The order is the
  order of `/mcp`: origin, HTTP method, size, rate limit, parse, version, admission,
  JSON-RPC method (the body is parsed before the rate limit only to name the report).
- After the second commit the REST and MCP answers of the dump were still byte for byte
  the same; only the card and `llms.txt` changed.
- Tests: one for each `Admission` against a public tool, a token tool, a text message and
  `GetTask`; a failing random source runs nothing (`-32603`); two equal bodies get other
  identifiers; the output `{"z":1.0,"big":1180591620717411303424,"a":-5}` is the same bytes
  in REST, MCP and A2A; caller text in errors is cut; a mutation test in
  `src/testkit/tests_a2a.rs` for each new testkit check.
- Each new guard was turned off one at a time, and at least one test failed each time:
  origin, size, `RateLimited`, `Unauthorized`, `Forbidden`, the token rule with
  `Anonymous`, `Allowed`, the version, the extra key, the second data part, `taskId`, the
  push configuration and the media type.

### Deviations and choices

- **Integral doubles.** The `a2a-sdk` client sends a data part as a protobuf `Value`, so
  `99` arrives as `99.0` and a tool with an integer field refused it. The A2A input now
  reads a double with no fraction and an absolute value below 2^53 as an integer, at every
  depth. A tool cannot tell `2.0` from `2` over A2A; the README lists it as a risk. The
  output is not touched.
- **No `data` in the 401, 403 and 429 errors of `/a2a`.** MCP puts `{"code": …}` there;
  A2A wants `data` to be an array of typed details, and the HTTP status already says it.
- **A repeated `A2A-Version`** (header or query), or a header and a query that differ, is
  `-32009` with HTTP 200, not the 400 of the MCP headers: the version error of A2A is a
  JSON-RPC error.
- **A text part with a media type other than `text/plain`** is `-32005`, as a data part.
- **An empty `taskId`** counts as absent (ProtoJSON writes no empty text).
- **`ListTasks`** checks every filter (review L5): `pageSize` 1 to 100 (absent means 50),
  `status` a name of `TaskState`, `historyLength` 0 or more, an empty `pageToken`, and the
  types of the other fields; else `-32602` with the field. `10.0` is read as `10`.
- **A notification** gets 202 with no body, as at `/mcp` (review L4; the ticket said
  `-32600`, which JSON-RPC 2.0 forbids).
- **Input that does not fit the tool** is `invalid_request` in the report (review L3).
- **The exact number parse** (review H1): the crate enables `float_roundtrip`. At REST and
  MCP only the text of an input error that repeats a long number changes (42 of 318
  answers compared with v0.5.0, six numbers that 0.5.0 read wrongly).
- **The artifact name** is the name of the tool.
- **`site/`** is unchanged: it describes the released 0.5.0, and that is still true. The
  release must change the risk "A2A clients find no A2A interface" and the view table of
  `site/src/crates/agent-surface.html`.
- The README is 410 lines (296 before): the A2A sections, the upgrade notes and the
  measurements.
- The release is 0.6.0 (review L8): `Paths` and `Interface` break a build that names every
  field or variant.

### Measurements

- The agent card of the example server grows from 3,087 to 5,811 bytes (+2,724; 1,519
  gzip). Most of it is the input schema of each skill in the `skill-call/v1` extension.
- Wasm of the six-tool test registry, one run (rustc 1.99.1, LTO, no `wasm-opt`): v0.5.0
  620,499 bytes (201,563 gzip), now 788,769 (256,604): +103,768 for the A2A endpoint with
  `getrandom`, +64,502 for `float_roundtrip`.
- Native time per call: A2A `SendMessage` 7.7 µs, MCP `tools/call` 1.9 µs (1.8 in
  v0.5.0), REST 1.2 µs; about 3 µs of the A2A call are the random source on macOS.
- After the fixes, 16 more guards were turned off one at a time; each made a test fail.
- `check.py` (local, 2026-12-23): `OK`. 27 MCP answers valid against the schemas of the
  four revisions; the card valid against `a2a.json` and as the protobuf `AgentCard`; 9 A2A
  answers of the `a2a-sdk` 1.4.1 client made from the card URL only, 4 results valid
  against `a2a.json` and every error as the client expects; UTCP and OpenAPI valid. The
  first run found the integral doubles. `mcp_sdk.mjs`: `OK` for the five runs.

### Not verified

- A deployed Worker (CPU time, and `getrandom` at run time).
- A2A clients other than `a2a-sdk` 1.4.1 (and `@a2a-js/sdk` 1.3.0, which the review ran).
- A second review of the fixes by a fresh agent.

### Closed

The owner said yes to the release on 2026-12-23, on the condition that the checks find no
problem. The CTO session read every change, ran all gates and both conformance scripts
again on the corrected code, and released it as 0.6.0.
