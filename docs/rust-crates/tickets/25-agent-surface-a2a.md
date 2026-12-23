---
type: Ticket
title: "25 — agent-surface: tools callable by A2A messages"
description: One more view of the registry, at /a2a — an A2A 1.0 message names a tool and its input, and the answer is a finished task with the result; nothing is stored.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["15"]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-23T16:49:18+09:00" }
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
  JSON-RPC message without `id` runs nothing and is `-32600`.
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

- [ ] An A2A client that knows only the card calls a tool and gets its result
- [ ] No message runs a token tool without `Admission::Allowed`
- [ ] MCP and REST answers did not change
- [ ] The review is done and its findings are corrected
- [ ] The owner said yes to the release
