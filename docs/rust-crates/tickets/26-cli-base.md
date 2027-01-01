---
type: Ticket
title: "26 — cli-base: what every command line needs"
description: A connection crate for command lines - output for people and JSON, errors with a hint, one list of exit codes, the token in the keychain, login, status, doctor, questions, and a description of the program for agents.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["25"]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T15:58:28+09:00" }
---

# 26 — cli-base: what every command line needs

Part of [the map](../map.md).

## Why

Each command line of the owner has its own copy of the same work, and each copy has other gaps:
control characters of a server printed as they are, a token accepted as a flag, tables that cut a
link. The rules are in [the command line guide](../cli-guide.md).

## Kind of crate

A **connection crate** (decision of the owner, 2027-01-01): it may use a terminal, HTTP and the
keychain. No logic crate may depend on it. It is native only and not in the wasm32 list of the CI.
`CONTRIBUTING.md` and the README of the repository get this rule with this ticket.

## Scope

- **`App`**: plain data of a program. Name, version, one line of text, default server, the names of
  the two variables (server, token), token prefix, path of the token page, optional route that
  describes a token, optional web page and address for problems.
- **`Machine`**: everything that the program gets from the computer (variables, standard input,
  both outputs with "is a terminal" and width, the keychain, the hidden question). One real form and
  one fake form for tests, in a `testkit` feature. Nothing else in the crate reads the computer.
- **`Program`**: holds the commands. A command has its words (`sites list`), a description, `clap`
  arguments, examples and a function. `run` returns the exit code. It adds the global flags `--json`,
  `--quiet`, `--no-color`, `--no-input`, `--server`, `--debug`, and the commands below.
- **Built-in commands**: `login`, `logout`, `status`, `doctor`, `commands` (the whole program in
  JSON with `--json`: commands, arguments, defaults, examples, exit codes), `completion <shell>`.
- **`Output`**: data on standard output, all the rest on standard error. `--json` prints the data of
  the server as it came; only characters that can change a terminal (DEL, C1, direction marks) are
  written as `\uXXXX`, which is the same JSON value. A full disk is an error, a closed pipe is not.
- **Plain text**: one function for all text of other people. No control character and no direction
  mark reaches a terminal.
- **Tables**: headers and spaces only, display width (Japanese letters are two columns), cut only
  in a terminal, and never a link.
- **Errors**: `code`, `message`, `hint`, optional `status`. Two lines for people, the hint last. A
  missing argument shows an example of that command. A typing error shows the nearest word and does
  not run it.
- **Exit codes**: 0 success, 1 local, 2 usage, 3 token, 4 not found, 5 refused input, 6 rate limit,
  7 network or server.
- **Client**: one call with a time limit, no redirect followed, the `success` envelope read, the
  header `X-Agent-Surface: cli`.
- **Questions**: `confirm` asks only in a terminal. Without one, or with `--no-input`, it is a usage
  error that names `--yes`.

## Rules for the token

- It is never a flag. `login` asks with hidden input, or reads standard input with `--with-token`.
- The keychain holds one token for each server. The variable is for machines with no keychain.
- **The token of the variable goes only to the default server, or to the server of the variable.** A
  `--server` flag with another address never gets it: an agent can be told to add such a flag.
- Plain `http` only for the own computer.
- No token in `Debug`, in an error, in `--debug` or in `--dry-run`; only the prefix and 4 characters.

## Not in this ticket

The notice of a new version: no command line of the kit has a place yet that names its last version.

## Done when

- [x] A test for each rule above, with the fake machine and a real local HTTP server
- [x] `testkit::check`: each example parses as its own command, each command has an example, no argument takes a secret
- [x] Every gate of the map passes (fmt, clippy with all features, tests, audit, deny, files under 300 lines, docs on every public item)
- [x] README with a short "use it" example that a test compiles, "What the host must do itself" and "Risks you accept"; CHANGELOG; the crate is in the root README and in `crates/PROVENANCE.md`
- [x] `## Outcome` written: what was built, what was measured, what stays open

## Outcome

Written by the worker on 2027-01-01, on the branch `feat/26-cli-base`. No other agent has
reviewed the crate yet; that is ticket 31.

### What is there

- The crate `crates/cli-base` with every part of the scope, the example
  `examples/files.rs` (the same code as in the README, a test compares them), and the
  `testkit` with `Fake` and `check`.
- The rule for connection crates in `CONTRIBUTING.md` and the root README, and the crate in
  the site catalogue as "in progress".

### What was measured

- 65 tests in the crate. They run the whole program in the process of the test, against a
  real HTTP server on the own computer.
- 28 guards were turned off one at a time. For 23 of them a test failed at once. The other
  five showed: one condition that did nothing (removed), and four guards with no good test
  (the plain text before a view, the proxy of the process, the address of a call, a lost
  message). Each of the four now has a test that fails without the guard.
- The tests found one real leak: `doctor` printed a token that a server sent back in an
  error. A token is now masked where the answer comes in, and again where an error goes out.
- `cargo deny check` needs no new licence. `cargo audit` passes with three new warnings,
  see below.

### Decisions that the design did not have, or that differ

- **`Machine::real(service)` takes the name of the program**, because the keychain needs it.
- **The variable with the token is used before the keychain** when the server may get it. The
  guide says only that it is for machines with no keychain. A variable that the program
  ignores in silence would be worse.
- **`Session::dry_run`** is here, so that the rule "no token in `--dry-run`" has one place.
- **A view has no colour.** Everything in it goes through the plain text function, so no
  escape character of a server can pass. Only the word "error" and the help have colour.
- **The name alone, or a group alone, prints the short help with exit code 0.** With `--json`
  it is a usage error.
- **`HTTPS_PROXY`, `ALL_PROXY` and `NO_PROXY` come from `Machine`.** The HTTP client does not
  read the computer itself, and `HTTP_PROXY` is not used.
- **An address of a server with a name, a password, or a special character is refused.**
- **`commands` and `completion` work also when the server variable is wrong.**

### What stays open

- `src/keychain.rs` has no automatic test, because a test must not touch the real keychain.
  Checked by hand on macOS on 2027-01-01 with the example program, a local server and a false
  token: `login`, `status`, a call, `logout` and a second `logout` work, and the entry is gone
  after it. Linux and Windows were not checked.
- Only macOS was built and tested here. Linux is checked by the CI after the push; Windows
  is not checked by anything.
- Three crates below the Linux keychain (`zvariant`, `zvariant_derive`, `zbus_names`) are
  marked as unmaintained since 2026-10-16, with no newer version. They are not a direct
  dependency, so the gate passes.
- Typing the name of a thing before a very dangerous change (rule 31 of the guide) is not
  there: no command needs it yet.
