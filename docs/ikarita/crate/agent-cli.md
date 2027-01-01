---
type: Part
title: "crate agent-cli"
description: "The command line of an agent-surface registry: one command for each tool, with typed flags, --dry-run, a question before a dangerous call, tables and the exact command for the next page. On top of cli-base."
x-ikarita-format: "1"
---

[Map](../README.md) › crate `agent-cli`

# crate `agent-cli`

- Kind: crate
- Output: library
- Code: [`crates/agent-cli/src/lib.rs`](../../../crates/agent-cli/src/lib.rs)

## What it does

The `description` in `Cargo.toml`: The command line of an agent-surface registry: one command for each tool, with typed flags, --dry-run, a question before a dangerous call, tables and the exact command for the next page. On top of cli-base.

The doc comment:

> The command line of a tool registry.
>
> [`add_tools`] adds one command for each tool of an
> [`agent_surface::Registry`] to a [`cli_base::Program`]. A tool needs no
> more information: `list_items` is the command `list-items`, each input
> field is a flag, and the example is the example of the tool. A
> [`ToolCommand`] gives a tool better words, positional fields, a table, a
> next page and more.
>
> - The request is the one of [`agent_surface::rest::client_request`], so it
>   is always the request that the REST interface reads.
> - The token goes only to a tool with [`agent_surface::Access::Token`].
> - A tool that changes something has `--dry-run`. A tool that can remove or
>   overwrite data asks first, and has `--yes`.
> - Nothing that the server sends becomes a flag or a second command in the
>   command for the next page.
> - A tool with a mistake in its [`ToolCommand`] gets no command, so the
>   mistake cannot make a wrong request. `testkit::check` names the mistake.
>
> [`call`] and [`dry_run`] are for a command that a product writes by hand.
>
> This is a connection crate, as `cli-base`: it is native only, and no logic
> crate depends on it.

## Entry points and pages

None.

## Uses

- [crate `agent-surface`](agent-surface.md) · exact · Cargo dependency, `use` line, and 5 relations of parts inside · [`crates/agent-cli/Cargo.toml:14`](../../../crates/agent-cli/Cargo.toml#L14)
- [crate `cli-base`](cli-base.md) · exact · Cargo dependency, `use` line, and 12 relations of parts inside · [`crates/agent-cli/Cargo.toml:15`](../../../crates/agent-cli/Cargo.toml#L15)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__agent_cli("crate agent-cli · library"):::this
  crate__agent_surface("crate agent-surface · library")
  crate__cli_base("crate cli-base · library")
  crate__agent_cli --> crate__agent_surface
  crate__agent_cli --> crate__cli_base
  classDef this stroke-width:3px
```

## Inside

This part has 12 parts inside, 2 related parts outside and 42 relations.

The picture is too large for this page. Run `ikarita open` to see it in the interactive page.

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `agent-cli::testkit`](agent-cli/testkit.md) · For the tests of a program (feature `testkit`): a check of the commands against the registry. · uses 6, used by 0

### Row 2

- [module `agent-cli::mistakes`](agent-cli/mistakes.md) · Mistakes in the data of the product, and tools that a command line cannot call completely. · uses 5, used by 1
- [module `agent-cli::prepared`](agent-cli/prepared.md) · One tool with its command: from the arguments to the answer. · uses 8, used by 2

### Row 3

- [module `agent-cli::field`](agent-cli/field.md) · The input fields of a tool as arguments of a command, and back. · uses 8, used by 4
- [module `agent-cli::line`](agent-cli/line.md) · A tool input as the command line that gives it: for the next page, for the example in the help, and for the question before a dangerous call. · uses 3, used by 3
- [module `agent-cli::value`](agent-cli/value.md) · From the arguments that a person gave to the value of an input field. · uses 4, used by 1
- [module `agent-cli::view`](agent-cli/view.md) · The text for people when a tool has no view of its own. · uses 4, used by 1

### Row 4

- [module `agent-cli::command`](agent-cli/command.md) · What a product can say about the command of one tool. · uses 1, used by 4
- [module `agent-cli::names`](agent-cli/names.md) · Names: of a field on the command line, and of a command in the help. · uses 0, used by 3
- [module `agent-cli::request`](agent-cli/request.md) · From a tool input to one call of the server. · uses 2, used by 1
- [module `agent-cli::scan`](agent-cli/scan.md) · What a JSON parser does not tell: the order of the names in an object, and the numbers as they were written. · uses 1, used by 3
- [module `agent-cli::schema`](agent-cli/schema.md) · What a JSON Schema says about one value of the command line. · uses 0, used by 5
