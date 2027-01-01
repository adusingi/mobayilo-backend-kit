---
type: Part
title: "module agent-surface::a2a"
description: "An A2A 1.0 server over the JSON-RPC binding, a thin adapter over the registry: a message names a tool and its input, and the answer is a finished task with the result."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-surface`](../agent-surface.md) › module `agent-surface::a2a`

# module `agent-surface::a2a`

- Kind: module
- Code: [`crates/agent-surface/src/a2a/mod.rs`](../../../../crates/agent-surface/src/a2a/mod.rs)

## What it does

> An A2A 1.0 server over the JSON-RPC binding, a thin adapter over the
> registry: a message names a tool and its input, and the answer is a
> finished task with the result. Nothing is stored and nothing streams.
>
> The checks run in the order of `/mcp`, with the same code
> ([`crate::rpc`]): the browser origin, the body size (64 KiB), the rate
> limit of the host, the JSON-RPC parse (one request; no batches), the
> `A2A-Version`, the host's refusal of the caller, then the method. A body
> that is not valid gets the refusal too, because a host may leave out the
> body of a caller that it refused. A token tool runs only with
> [`Admission::Allowed`]. A notification (no `id`)
> runs nothing and gets 202 with no body, as JSON-RPC 2.0 says.
>
> A JSON-RPC result or error is HTTP 200, as the binding wants; a refusal
> of the host is 401 (with `WWW-Authenticate`), 403 or 429 (with
> `Retry-After`), a large body 413 and another HTTP method 405, as at
> `/mcp`.
>
> [`Admission::Allowed`]: crate::Admission::Allowed

## Entry points and pages

None.

## Uses

- [module `agent-surface::binding`](binding.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/a2a/methods.rs:13`](../../../../crates/agent-surface/src/a2a/methods.rs#L13)
- [module `agent-surface::error`](error.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/a2a/answer.rs:13`](../../../../crates/agent-surface/src/a2a/answer.rs#L13)
- [module `agent-surface::http`](http.md) · approximate · `use` line, path in the code, and 2 relations of parts inside · [`crates/agent-surface/src/a2a/mod.rs:42`](../../../../crates/agent-surface/src/a2a/mod.rs#L42)
- [module `agent-surface::registry`](registry.md) · approximate · `use` line, and 1 relation of a part inside · [`crates/agent-surface/src/a2a/mod.rs:43`](../../../../crates/agent-surface/src/a2a/mod.rs#L43)
- [module `agent-surface::rpc`](rpc.md) · approximate · `use` line, path in the code, and 8 relations of parts inside · [`crates/agent-surface/src/a2a/mod.rs:45`](../../../../crates/agent-surface/src/a2a/mod.rs#L45)
- [module `agent-surface::text`](text.md) · approximate · 3 relations of parts inside · [`crates/agent-surface/src/a2a/message.rs:20`](../../../../crates/agent-surface/src/a2a/message.rs#L20)
- [module `agent-surface::tool`](tool.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/a2a/methods.rs:18`](../../../../crates/agent-surface/src/a2a/methods.rs#L18)

Indirect: 1 more part, through the parts above.

## Used by

- [module `agent-surface::serve`](serve.md) · approximate · path in the code · [`crates/agent-surface/src/serve.rs:22`](../../../../crates/agent-surface/src/serve.rs#L22)
- [module `agent-surface::testkit`](testkit.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/testkit/a2a.rs:12`](../../../../crates/agent-surface/src/testkit/a2a.rs#L12)
- [module `agent-surface::views`](views.md) · approximate · 1 relation of a part inside · [`crates/agent-surface/src/views/card.rs:13`](../../../../crates/agent-surface/src/views/card.rs#L13)

Indirect: 1 more part, through the parts above.

## Neighbours

This part has too many neighbours for a picture on this page. Run `ikarita open` to see them in the interactive page.

## Inside

This part has 6 parts inside, 7 related parts outside and 21 relations.

The picture is too large for this page. Run `ikarita open` to see it in the interactive page.

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `agent-surface::a2a::methods`](a2a/methods.md) · The A2A 1.0 methods. · uses 10, used by 0
- [module `agent-surface::a2a::version`](a2a/version.md) · The `A2A-Version` rule (A2A 1.0, section 3.6): the header, else the query parameter of the same name; only major and minor count (`1.0.1` is `1.0`); an absent or empty value means 0.3. · uses 4, used by 0

### Row 2

- [module `agent-surface::a2a::answer`](a2a/answer.md) · The results of `SendMessage` as A2A 1.0 writes them (ProtoJSON: field names in lowerCamelCase, enums by their proto names, an empty optional field left out): a finished `Task`, or a `Message` from the agent. · uses 1, used by 1
- [module `agent-surface::a2a::error`](a2a/error.md) · The A2A errors of the JSON-RPC binding (A2A 1.0, sections 5.4 and 9.5): the codes, the `google.rpc.ErrorInfo` detail that each A2A error carries, the `google.rpc.BadRequest` detail of invalid params, and the outcome code of the usage report. · uses 1, used by 4
- [module `agent-surface::a2a::list`](a2a/list.md) · `ListTasks` (A2A 1.0, `ListTasksRequest`): an empty page, because no task is kept, after a check of every filter, as the standard asks (3.3.2). · uses 2, used by 1
- [module `agent-surface::a2a::message`](a2a/message.md) · The params of an A2A `SendMessage` (`SendMessageRequest`), read once: a skill call (exactly one data part `{ "skill", "input" }`) or a message with text only. · uses 3, used by 1
