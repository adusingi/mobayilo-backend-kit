---
type: Part
title: "crate cli-base"
description: "What every command line needs: output for people and JSON, errors with a hint, one list of exit codes, the token in the keychain, login, status, doctor, questions, and a description of the program for agents."
x-ikarita-format: "1"
---

[Map](../README.md) › crate `cli-base`

# crate `cli-base`

- Kind: crate
- Output: library
- Code: [`crates/cli-base/src/lib.rs`](../../../crates/cli-base/src/lib.rs)
- Tags: `clap`, `reqwest`

## What it does

The `description` in `Cargo.toml`: What every command line needs: output for people and JSON, errors with a hint, one list of exit codes, the token in the keychain, login, status, doctor, questions, and a description of the program for agents.

The doc comment:

> What every command line needs, one time.
>
> A product describes itself as plain data ([`App`]), adds its commands
> ([`Entry`]) to a [`Program`] and calls [`Program::main`]. The program then
> has:
>
> - data on standard output and all the rest on standard error, for people
>   or as JSON with `--json` ([`Output`]);
> - errors with a fixed code, a message and a hint ([`CliError`]), and one
>   list of exit codes ([`Exit`]);
> - text of other people as plain text ([`plain`]), and tables that never
>   cut a link ([`Table`]);
> - calls to one server with limits and no redirect ([`Session::call`]);
> - a token in the keychain that is never shown and never goes to a server
>   that only a flag named ([`Session::token`]);
> - the commands `login`, `logout`, `status`, `doctor`, `commands` and
>   `completion`.
>
> Everything that comes from the computer goes through [`Machine`], so a
> test runs the whole program in its own process (feature `testkit`).
>
> This is a connection crate: it uses the terminal, HTTP and the keychain.
> It is native only, and no logic crate depends on it.

## Entry points and pages

None.

## Uses

None.

## Used by

- [crate `agent-cli`](agent-cli.md) · exact · Cargo dependency, `use` line, and 12 relations of parts inside · [`crates/agent-cli/Cargo.toml:15`](../../../crates/agent-cli/Cargo.toml#L15)

## Neighbours

```mermaid
flowchart TB
  crate__agent_cli("crate agent-cli · library")
  crate__cli_base("crate cli-base · library"):::this
  crate__agent_cli --> crate__cli_base
  classDef this stroke-width:3px
```

## Inside

This part has 20 parts inside, 1 related part outside and 71 relations.

The picture is too large for this page. Run `ikarita open` to see it in the interactive page.

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `cli-base::builtin`](cli-base/builtin.md) · The commands that every program has. · uses 9, used by 1
- [module `cli-base::credentials`](cli-base/credentials.md) · The token of a run: where it comes from, and how to repair it. · uses 3, used by 0
- [module `cli-base::table`](cli-base/table.md) · Tables: headers and spaces only, one record on each line. · uses 2, used by 0
- [module `cli-base::testkit`](cli-base/testkit.md) · For the tests of a program (feature `testkit`): a computer that is not real, and a check of all commands. · uses 5, used by 1

### Row 2

- [module `cli-base::entry`](cli-base/entry.md) · One command: its words, its help, its arguments and its function. · uses 2, used by 3
- [module `cli-base::program`](cli-base/program.md) · A program: its commands, and one run of it. · uses 9, used by 4

### Row 3

- [module `cli-base::client`](cli-base/client.md) · One HTTP call: a time limit, a size limit and no redirect. · uses 6, used by 2
- [module `cli-base::session`](cli-base/session.md) · One run of a program: what the function of a command works with. · uses 8, used by 4

### Row 4

- [module `cli-base::machine`](cli-base/machine.md) · Everything that a program gets from the computer, in one place, so that a test can give it a computer of its own. · uses 2, used by 6
- [module `cli-base::output`](cli-base/output.md) · Where data and messages go, and in which form. · uses 5, used by 5

### Row 5

- [module `cli-base::answer`](cli-base/answer.md) · The answer of a server: the `success` envelope, and what a refusal means. · uses 2, used by 1
- [module `cli-base::error`](cli-base/error.md) · The errors of a program and the one list of exit codes. · uses 2, used by 14
- [module `cli-base::help`](cli-base/help.md) · The text after the list of commands in the help of the program. · uses 2, used by 1
- [module `cli-base::keychain`](cli-base/keychain.md) · The keychain of the operating system: macOS Keychain, Windows Credential Manager, and the Secret Service on Linux. · uses 2, used by 1
- [module `cli-base::server`](cli-base/server.md) · Which server the program calls: the flag, the variable or the default. · uses 2, used by 2
- [module `cli-base::usage`](cli-base/usage.md) · Errors of the command line: the message of `clap` in our form, with a hint that the person or the agent can use at once. · uses 6, used by 1

### Row 6

- [module `cli-base::app`](cli-base/app.md) · The plain data of a program. · uses 0, used by 7
- [module `cli-base::plain`](cli-base/plain.md) · Text of other people as plain text for a terminal: no control character, no direction mark and no invisible character, and one line stays one line. · uses 0, used by 10
- [module `cli-base::shell`](cli-base/shell.md) · A value as one word of a command line that a person can copy. · uses 1, used by 1
- [module `cli-base::token`](cli-base/token.md) · A token: its shape, and the one way to show it. · uses 1, used by 7
