---
type: Changelog
title: cli-base changelog
description: Changes of the cli-base crate, newest first.
tags: [rust, cli, changelog]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T19:21:52+09:00" }
---

# Changelog

## 0.7.0 — 2027-01-01

Added (ticket 26): the crate.

- `App`, `Program`, `Entry` and `Session`: a program as plain data and its commands.
- `Output`, `View`, `Table` and `plain`: text for people, JSON as the server sent it.
- `CliError` and `Exit`: errors with a hint, and one list of exit codes.
- `shell_word`: a value as one word of a command that a person can copy.
- The commands `login`, `logout`, `status`, `doctor`, `commands` and `completion`.
- `testkit`: `Fake`, a computer for tests, and `check` for all commands of a program.

Changed before the first release (review 31):

- `ApiCall` has the field `repeatable`. A change whose answer was lost is `answer_lost` and not
  `network_error`, and no hint says to send it again.
- `Entry` has `reads`, `changes`, `removes`, `needs_token` and `output`. `commands --json` shows them,
  with the form of each command and argument, and `testkit::check` wants them.
- The repair for a refused token names the variable when the token comes from there, and the
  permission that is missing.
- "Did you mean" is the whole command, and a value that needs `=` gets it.
- Invisible characters are removed. The text of an error is plain and has at most 500 characters,
  also with `--json`.
- A title with emoji does not stop a table, and a long cell does not fill the other rows with spaces.
- A token with invisible characters in it is masked, and a password in a server address is not shown.
- An answer that only `--json` can print is `unreadable_answer` (exit 1) and not `network_error`.
- `login --with-token` asks in a terminal. `doctor` says "unknown" for a token that nobody checked.
- `Session::require_token`, for the check before a question. `Fake` sets each terminal alone.
- The name of a missing permission is masked as every other text of a server, also in `doctor`.
- After a change, a 303 is an answer that can mean "done", so the hint says to look first.
- `login` says that it can overwrite something: the token that was saved before.
- Private now: `TokenStore`, `CliError::from_status`, `plain::lines`.
