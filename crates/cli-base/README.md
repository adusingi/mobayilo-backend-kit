---
type: Guide
title: cli-base
description: What every command line needs, one time — output for people and JSON, errors with a hint, one list of exit codes, the token in the keychain, login, status, doctor, questions, and a description of the program for agents.
tags: [rust, cli, agents, keychain, security]
---

# cli-base

Maintained by adusingi. AI tools wrote much of the code.

What every command line needs, one time. You describe your program as plain data and add
your commands. The crate does the rest: output, errors, help, the token, the calls to your
server, and the commands `login`, `logout`, `status`, `doctor`, `commands` and
`completion`. The rules behind it are in the
[command line guide](../../docs/rust-crates/cli-guide.md).

This is a **connection crate**: it uses the terminal, HTTP and the keychain. It is native
only (macOS, Linux, Windows), and no logic crate of this repository depends on it.

## What it guarantees

- **Data goes to standard output, all the rest to standard error.** With `--json`, the data
  is the text of the server as it came, and each error is one line of JSON.
- **No control character, direction mark or invisible character of other people reaches a
  terminal.** For people they are removed. In the JSON data they are written as `\uXXXX`,
  which is the same value. U+200D and U+FE0F stay, because emoji need them.
- **Text is cut only in a terminal, and a link is never cut.** Widths are display widths: a
  Japanese letter is two columns. Without a terminal a column has at most 40 columns, and a
  longer text moves only the rest of its own line.
- **The text of an error is plain and short**, with `--json` too: a code and a message have
  at most 500 characters.
- **Each error has a code, a message and a hint.** A missing argument shows an example of
  that command. A typing error shows the whole command with the word corrected, and does not
  run it.
- **A hint never makes a change happen two times.** When the request went out and no good
  answer came back, the error is `answer_lost` (exit 7), and the hint says to look first. Only
  a call that is `repeatable`, or that was never sent, gets "try again".
- **The repair for a refused token is for the place of the token:** the variable or the
  keychain. When a good token does not have a permission, the hint gives the name of the
  permission from `WWW-Authenticate`.
- **One list of exit codes:** 0 success, 1 this computer, 2 usage, 3 token, 4 not found,
  5 refused input, 6 rate limit, 7 network or server.
- **A token is never a flag.** `login` asks with hidden input, or reads the standard input
  with `--with-token`. In a terminal it always asks.
- **The token of the variable goes only to the default server, or to the server of the
  server variable.** A `--server` flag with another address never gets it, because an agent
  can be told to add a flag. The keychain has one token for each server.
- **No output of the crate shows a token.** You see the prefix and 4 characters, also when
  a person types a token in the wrong place or a server sends it back in an error.
- **A call has limits:** 10 seconds to connect, 90 seconds in total, 32 MiB for the answer.
  No redirect is followed. Plain `http` works only for the own computer.
- **`commands --json` describes the whole program.** For each command: its form with the types,
  if it changes or removes something, if it needs a token, and the JSON Schema of its output.
- **A question is never the only way.** Without a terminal, or with `--no-input`, a question
  is a usage error that names `--yes`.

## Use it

1. Add the crate, and its `testkit` for the tests:

   ```toml
   [dependencies]
   cli-base = { git = "https://github.com/adusingi/mobayilo-backend-kit", tag = "<release>" }
   serde_json = "1"

   [dev-dependencies]
   cli-base = { git = "https://github.com/adusingi/mobayilo-backend-kit", tag = "<release>", features = ["testkit"] }
   ```

2. Describe the program and add the commands. This is the whole
   [`examples/files.rs`](examples/files.rs):

```rust
use cli_base::clap::{Arg, value_parser};
use cli_base::{ApiCall, App, Entry, Program, Table, View};
use serde_json::json;

const APP: App = App {
    name: "files",
    version: env!("CARGO_PKG_VERSION"),
    about: "Keep files and give each one a link",
    server: "https://files.example.com",
    server_variable: "FILES_SERVER",
    token_variable: "FILES_TOKEN",
    token_prefix: "files_",
    token_page: "/settings/tokens",
    token_route: Some("/api/v1/token"),
    website: Some("https://files.example.com"),
    issues: None,
};

/// The whole program.
pub fn program() -> Program {
    Program::new(APP).command(list())
}

fn list() -> Entry {
    let limit = Arg::new("limit")
        .long("limit")
        .value_parser(value_parser!(u32))
        .default_value("20")
        .help("The number of files");
    Entry::new(
        "list",
        "List the files, the newest first",
        |session, args| {
            let limit = args.get_one::<u32>("limit").copied().unwrap_or(20);
            let call = ApiCall::get(format!("/api/v1/files?limit={limit}"));
            let files = session.call(&call, true)?;
            session.output().print(&files, |data, layout| {
                let mut table = Table::new(["ID", "TITLE", "LINK"]);
                for file in data["files"].as_array().into_iter().flatten() {
                    let cell = |name: &str| file[name].as_str().unwrap_or_default();
                    table = table.row([cell("id"), cell("title"), cell("link")]);
                }
                View::new(table.render(layout)).note(format!("Total: {}", data["total"]))
            })
        },
    )
    .reads()
    .needs_token(true)
    .output(json!({ "type": "object", "properties": {
        "files": { "type": "array" },
        "total": { "type": "integer" },
    } }))
    .arg(limit)
    .example("files list")
    .example("files list --limit 5 --json")
}

fn main() -> std::process::ExitCode {
    program().main()
}
```

3. Check all commands in a test, and run the program on a computer that is not real:

   ```rust
   use cli_base::testkit::{Fake, check};

   #[test]
   fn the_commands_are_correct() {
       check(&program()).unwrap();
   }

   #[test]
   fn a_call_needs_a_token() {
       let run = Fake::new().run(&program(), ["files", "list"]);
       assert_eq!(run.exit, 3);
   }
   ```

   `check` finds a command with no example, an example that does not parse as its own
   command, two commands with the same words, an argument that takes a secret, and a command
   that does not say what it changes, if it needs a token and what it prints.

   `Fake::terminal` makes the input and both outputs a terminal. `stdin_terminal`,
   `stdout_terminal` and `stderr_terminal` set one of them, for example for `files list | other`.

## The parts

| Part | What it is for |
| --- | --- |
| `App` | The plain data of the program |
| `Program` | `group`, `command`, `run` for tests, `main` for the process |
| `Entry` | One command: words, help, `clap` arguments, examples, function; `reads`, `changes` or `removes`; `needs_token`; `output` |
| `ApiCall` | One call: method, path, body, and `repeatable` |
| `Session` | `call`, `dry_run`, `confirm`, `token`, `require_token`, `command` (a command for a hint), `output` |
| `Output` | `print` for the data of the server, `value` for your own data, `note`, `error` |
| `View`, `Layout`, `Table` | The text for people |
| `CliError`, `Exit` | An error and its exit code |
| `plain` | The plain text functions, for text that you print in another way |
| `shell_word` | A value as one word of a command that a person can copy |
| `Machine` | The computer: real, or the `Fake` of the testkit |

The server must answer with the envelope of [`agent-surface`](../agent-surface/README.md):
`{"success":true,"data":…}` or `{"success":false,"error":{"code","message"}}`. Each call has
the header `X-Agent-Surface: cli`.

## What the host must do itself

- **Print only through `Output`.** A `println!` of a text from the server has none of the
  guarantees above.
- **Put a text of other people through `plain::line`** before you give it to
  `Output::value` or write it into a hint. `Output::print` does it for you. In a note, use
  `plain::short`, which also cuts a long text.
- **Give a dangerous command a `--yes` flag and call `Session::confirm`.** The crate does
  not know which command is dangerous. Call `Session::require_token` before the question.
- **Set `repeatable` only for a call that can run two times with no harm.** The hint after a
  lost answer comes from it.
- **Choose a token prefix that is not a normal word.** The crate finds a token in an error
  by its prefix.
- **Give `token_route` if the server has one.** Without it, `login` saves a token that
  nobody checked, `status` says "not checked", and `doctor` says "unknown" (`"ok": null`).
- **Run `testkit::check` in a test.** Two arguments with one name stop a debug build, and in
  a release build they give a wrong result.
- **Do not call `Program::run` inside an async runtime.** The HTTP client blocks.

## Risks you accept

1. **The variable with the token is weaker than the keychain.** Other programs of the same
   user can read it. It is for machines with no keychain, such as a CI. When it is set, it
   is used before the keychain.
2. **Who can set your variables can choose the server.** The token of the variable goes to
   the server of the server variable. Only the flag is not trusted.
3. **`--yes` is not a protection.** An agent can add it alone. The protection is the
   permission of the token on the server.
4. **Plain text is not safe text.** A title can still hold an instruction for an agent, or a
   link to a bad site. An agent must read it as data.
5. **A proxy is used for `https`** when `HTTPS_PROXY` or `ALL_PROXY` is set, except for the
   hosts in `NO_PROXY`. It sees the name of the server and not the content.
6. **Certificates of the operating system are not used.** The crate has the list of Mozilla
   (`webpki-roots`), so a company proxy with its own certificate does not work.
7. **Some signs lose a part.** A flag of a region (such as Scotland) uses invisible characters
   and becomes a black flag. The joiner U+200C of Persian and the variants of some Japanese
   letters are removed too. `--json` has them all.
8. **The data of a command can hold a token.** When a route of your product gives a new
   token, `Output::print` shows it, because that is the answer.
9. **A token in pieces is not hidden.** When a server sends a token back with spaces or line
   breaks in it, the pieces stay in the text of the error. That server already had the token.

## Build and test

- `cargo test -p cli-base`
- `cargo run -p cli-base --example files -- --help`

The tests run the whole program in their own process, against a real HTTP server on the own
computer. No test uses the keychain of the computer, so that small part
(`src/keychain.rs`) has no automatic test.
