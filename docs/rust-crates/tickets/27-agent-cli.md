---
type: Ticket
title: "27 — agent-cli: the command line of a tool registry"
description: A connection crate that makes one command for each tool of an agent-surface registry, on top of cli-base.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["26"]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T16:16:46+09:00" }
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

- [x] The neutral registry of the tests of `agent-surface` works as a command line, end to end over HTTP: each tool, each error kind
- [x] `testkit::check`: a `ToolCommand` names a tool and fields that exist, no two commands have the same words, no clash with a built-in command, each example belongs to its own tool
- [x] Every gate of the map passes (fmt, clippy with all features, tests, audit, deny, files under 300 lines, docs on every public item)
- [x] README with a short "use it" example that a test compiles, "What the host must do itself" and "Risks you accept"; CHANGELOG; the crate is in the root README and in `crates/PROVENANCE.md`
- [x] `## Outcome` written: what was built, what was measured, what stays open

## Outcome

The check of the CTO session, before the merge, found one gap and corrected it with a test: on
Windows a next-page value such as `%NAME%` was written in the command, and `cmd.exe` would
replace it with the variable, which can hold the token. Such a value now gives no command.

Written by the worker on 2027-01-01, on the branch `feat/27-agent-cli`. No other agent has
reviewed the crate yet; that is ticket 31.

### What is there

- The crate `crates/agent-cli`: `add_tools`, `ToolCommand`, `Paging`, `call`, `dry_run` and
  `testkit::check`. The example `examples/catalog.rs` is the code of the README, a test compares
  them.
- The tests use the registry file of the tests of `agent-surface` itself, and a second registry with
  what that one does not have: each kind of field, pages, a tool that removes data, and answers
  with dangerous text.
- One correction in `agent-surface`: `client_request` sent a `null` in a path or query field as the
  text "null". Now it is no value.
- No change in `cli-base`.

### What was measured

- 43 tests in the crate. The end-to-end tests run the whole program against a real HTTP server on the
  own computer that answers from the same registry.
- 40 guards were turned off one at a time. For 38 of them a test failed at once. The other two (an
  empty page, an empty cursor: both would give the same next command with no end) had no test, and
  each has one now.
- The text of a shell word is read back by a real `sh`.

### Decisions that the design did not have, or that differ

- **A tool with a mistake in its `ToolCommand` gets no command in the program.** So the mistake
  cannot make a wrong request. `testkit::check` names it.
- **`--clear-<name>` sends an empty list for a list, and `null` for all the rest.** A list that the
  tool requires always has this flag: without it, nobody could send an empty list.
- **`dry_run` is public beside `call`,** so that a command by hand can have `--dry-run` with the same
  request.
- **A default is a default of the argument**, so `commands --json` shows it too. Only a value from the
  command line is sent.
- **The fields have the order of the server**, and the flags the order of the example of the tool. The
  JSON parser sorts them by name, so the order is read from the text.
- **Inside a next command no quote and no backslash is between single quotes,** because fish reads
  them in another way than `sh`. On Windows, a value that needs quotes gives no command.
- **A tool name that is also a normal word (`search`) is replaced in the help only between
  backticks.**
- **The flag `--json` is not in the next command**, because with `--json` there is no note.

### What stays open

- Only macOS was built and tested here. The rule for Windows has no test.
- A required field with a `--clear-` flag is shown as required in the help; the help of the flag says
  what it sends.
- An object inside the input is JSON text. There is no flag for each field inside it.
- With `--json` a list gives the cursor and not the next command, as the data of the server is not
  changed.
