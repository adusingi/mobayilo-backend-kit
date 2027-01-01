---
type: Guide
title: agent-cli
description: The command line of an agent-surface registry — one command for each tool, with typed flags, a dry run, a question before a dangerous call, tables and the exact command for the next page.
tags: [rust, cli, agents, tools]
---

# agent-cli

Maintained by adusingi. AI tools wrote much of the code.

The registry of [`agent-surface`](../agent-surface/README.md) already gives REST, OpenAPI,
MCP, A2A, UTCP and `llms.txt`. This crate gives the command line from the same registry, on
top of [`cli-base`](../cli-base/README.md). The rules behind it are in the
[command line guide](../../docs/rust-crates/cli-guide.md).

This is a **connection crate**: it is native only (macOS, Linux, Windows), and no logic crate
of this repository depends on it.

## What it guarantees

- **Each tool is a command, with no more information.** `list_items` is `list-items`, each
  input field is a flag with its type, and the help has an example that works.
- **The request is the one that the REST interface reads.** It comes from
  `agent_surface::rest::client_request`, never from a second copy of the rules. For a field that
  takes an id or a slug, digits are the id and all else is the slug. A value such as `007` is an
  error, because the server would read it as the record 7.
- **The token goes only to a tool with `Access::Token`.**
- **Not given, empty and `null` are three things.** `--text ''` sends an empty text,
  `--clear-text` sends `null`, and without a flag nothing is sent. The help shows the
  default of the schema, and the request does not have it.
- **A tool that changes something has `--dry-run`.** It shows the request that the real run
  sends, asks no question and sends nothing.
- **A tool with `destructive` asks first.** `--yes` answers. Without a terminal and without
  `--yes`, nothing is sent. The program checks that there is a token before it asks.
- **After a lost answer, only a tool with `read_only` or `idempotent` gets the hint "try again".**
- **A value never changes on the way.** A number with more digits than can be kept, also inside JSON
  text, and JSON text with the same name two times in one object, are errors. A cursor that was changed when it was read, or that is
  longer than 4,096 bytes, gives no command.
- **Nothing that the server sends becomes a flag or a second command.** In the command for the
  next page, each value is one shell word. A value with a control character gives no command.
- **The help uses the names of the commands,** not the names of the tools.
- **A command gives every input of its tool, or there is no command.** An input that is one of
  several forms (`oneOf`, as from `#[serde(flatten)]` on an enum), or that takes fields with any
  name, has no command. `testkit::check` names the tool and the reason.
- **A mistake in your own data makes no wrong request.** A tool with a mistake in its
  `ToolCommand` gets no command, and `testkit::check` says why.

## Use it

1. Add the crates, and the `testkit` for the tests:

   ```toml
   [dependencies]
   agent-cli = { git = "https://github.com/adusingi/mobayilo-backend-kit", tag = "<release>" }
   cli-base = { git = "https://github.com/adusingi/mobayilo-backend-kit", tag = "<release>" }

   [dev-dependencies]
   agent-cli = { git = "https://github.com/adusingi/mobayilo-backend-kit", tag = "<release>", features = ["testkit"] }
   ```

2. Add the tools of your `REGISTRY` to a program. This is
   [`examples/catalog.rs`](examples/catalog.rs):

```rust
use agent_cli::{ToolCommand, add_tools};
use cli_base::{App, Program};

const APP: App = App {
    name: "catalog",
    version: env!("CARGO_PKG_VERSION"),
    about: "Read and change the catalog",
    server: "https://catalog.example.com",
    server_variable: "CATALOG_SERVER",
    token_variable: "CATALOG_TOKEN",
    token_prefix: "cat_",
    token_page: "/settings/tokens",
    token_route: None,
    website: None,
    issues: None,
};

/// More about some of the tools. The others need nothing.
pub const COMMANDS: &[ToolCommand] = &[
    ToolCommand::new("list_items")
        .words("items list")
        .columns(&["id", "title", "tags"])
        .examples(&[
            "catalog items list",
            "catalog items list --tag tools --json",
        ]),
    ToolCommand::new("get_item")
        .words("items get")
        .positional(&["id"])
        .rename(&[("id", "id-or-slug")]),
];

/// The whole program: one command for each tool of the registry.
pub fn program() -> Program {
    let program = Program::new(APP).group("items", "Read the items");
    add_tools(program, &REGISTRY, COMMANDS)
}

fn main() -> std::process::ExitCode {
    program().main()
}
```

3. Check the commands in a test:

   ```rust
   #[test]
   fn the_commands_are_correct() {
       agent_cli::testkit::check(&program(), &REGISTRY, COMMANDS).unwrap();
   }
   ```

   It finds a `ToolCommand` for a tool or a field that does not exist, two commands with the
   same words, a clash with a command or a flag of every program, a tool that a command cannot call
   completely, and an example that does not parse as its own command. It also runs the check of `cli-base`.

## What a command looks like

```console
$ catalog items get saw
id: 2
slug: saw
title: Saw
tags: tools
$ catalog rename-item --id 1 --title 'Big hammer' --dry-run
PATCH https://catalog.example.com/api/v1/items/1
Authorization: Bearer cat_Ab12…

{"title":"Big hammer"}
Nothing was sent
```

| Field in the schema | On the command line |
| --- | --- |
| Text | `--title 'A castle'` |
| Whole number, number | `--limit 5`, `--weight -1.5` |
| Yes or no | `--pinned`, `--pinned=false` |
| Fixed choices | `--state open`. The help lists the choices |
| A list of these | `--tags a --tags b` |
| Everything else | JSON text: `--more '{"a": "b"}'` |

The view of an answer, when a tool has no `view` of its own:

- A list, or an object with one list in it, is a table. A list of texts is one line for each.
  The other fields of the object, such as the total, go to standard error.
- Every other object is `name: value` lines: `owner.name: Ana`.
- The fields have the order of the server. `--json` prints the data as it came.

## What `ToolCommand` can say

| Method | What it does |
| --- | --- |
| `words` | The words: `items list` |
| `positional` | Fields without a flag. Best is one, the thing itself |
| `rename` | Another name for a field |
| `clear` | A `--clear-<name>` flag: `null`, or an empty list for a list. A required list, and a required field that can be `null`, always have it |
| `columns` | The columns of the table. `owner.name` goes inside an object |
| `paging` | `Paging::Next` for a cursor, `Paging::Offset` for a number of records |
| `examples` | Your own examples |
| `view` | Your own text for people |
| `question` | The question before a dangerous call: `Delete the item {id}?` |

For a command that you write by hand, `agent_cli::call` calls a tool with a JSON input and the
same rules for the request and the token. `agent_cli::dry_run` shows that request.

## What the host must do itself

- **Run `testkit::check` in a test.** Without it, a tool with a mistake is only missing from the
  program, and nobody tells you. Run also `agent_surface::testkit::check` for the registry.
- **Set `Effects` correctly.** `--dry-run`, the question, `--yes` and the hint after a lost answer
  come from it. A tool that removes data and does not say `destructive` asks nothing.
- **Split a tool whose input is one of several forms,** or write its command by hand with
  `agent_cli::call`. Then `testkit::check` still names the tool, so leave it out of the registry that
  you give to `add_tools`.
- **Call `Session::confirm` in a command by hand** that can remove data. `call` asks nothing.
- **Give `words` with two words a line of help** with `Program::group`.
- **Release the command line when the registry changes.** An old program has the old tools.
- **Do all that the README of `cli-base` asks.**

## Risks you accept

1. **The command for the next page is for a POSIX shell, and also for fish.** A value from the
   server with a special character is in single quotes. On Windows such a value gives no command,
   because `cmd.exe` does not know these quotes. In PowerShell on another system, a value with a
   backslash is another value.
2. **The server chooses the next page.** A bad server can send the same cursor again and again.
   An agent that follows it needs its own limit.
3. **`--yes` is not a protection.** An agent can add it alone. The protection is the permission of
   the token on the server.
4. **The limits of a value are not checked here.** A number that is too large goes to the server,
   which refuses it (exit code 5).
5. **The generic view guesses what a page is.** An object with one list and no `id` can be a record
   of your product. Set `columns` or `view` when the guess is wrong.
6. **The risks of `cli-base`** are also yours: the variable with the token, the proxy, text that is
   plain and not safe.

## Build and test

- `cargo test -p agent-cli`
- `cargo run -p agent-cli --example catalog -- --help`

The tests run the whole program against a real HTTP server on the own computer. That server answers
from the same registry. No test uses the keychain of the computer.
