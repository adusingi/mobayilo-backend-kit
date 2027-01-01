---
type: Ticket
title: "27 — agent-cli: the command line of a tool registry"
description: A connection crate that makes one command for each tool of an agent-surface registry, on top of cli-base.
x-wayfinder-type: task
x-wayfinder-status: open
x-wayfinder-blocked-by: ["26"]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T16:20:00+09:00" }
---

# 27 — agent-cli: the command line of a tool registry

Part of [the map](../map.md).

## Why

The registry of `agent-surface` already gives REST, OpenAPI, MCP, A2A, UTCP and `llms.txt`. The
command line is the one interface that each product still writes by hand.

## Scope

- **One function adds the tools of a `Registry` to a `Program` of `cli-base`.** A tool with no more
  information is already a good command: `list_items` is `list-items`, each input field is a flag, and
  the example is made from the example of the tool.
- **`ToolCommand`**: optional plain data for one tool. Words of the command, positional fields, other
  names of fields, fields that `--clear-<name>` sets to `null`, columns of the table, paging, examples,
  a view function, the question before a destructive call. Every field has a default.
- **Fields** come from the path and query parameters and from the input schema: text, whole number,
  number, yes/no (`--flag` and `--flag=false`), lists (the flag repeats), fixed choices (also behind
  `$ref`, `oneOf` and an optional type), anything else as JSON text. The help shows the default.
- **Request** through `agent_surface::rest::client_request` (done in this line), never a second copy.
- A tool that changes something has `--dry-run`. A destructive tool asks first, and has `--yes`.
- The token is sent only for a tool with `Access::Token`.
- **Generic view**: a list is a table, an object is `name: value` lines, a list of texts is one line
  for each. Totals and the next page go to standard error, **with the exact next command**. A value
  from the server inside such a command is one shell word, and a value with a control character gives
  no command.
- The help uses the names of the commands: a tool name in a description is replaced.
- `agent_cli::call` for commands that a product writes by hand beside the others.

## Done when

- [ ] The neutral registry of the tests of `agent-surface` works as a command line, end to end over HTTP: each tool, each error kind
- [ ] `testkit::check`: a `ToolCommand` names a tool and fields that exist, no two commands have the same words, no clash with a built-in command, each example belongs to its own tool
- [ ] Every gate of the map passes (fmt, clippy with all features, tests, audit, deny, files under 300 lines, docs on every public item)
- [ ] README with a short "use it" example that a test compiles, "What the host must do itself" and "Risks you accept"; CHANGELOG; the crate is in the root README and in `crates/PROVENANCE.md`
- [ ] `## Outcome` written: what was built, what was measured, what stays open
