---
type: Changelog
title: cli-base changelog
description: Changes of the cli-base crate, newest first.
tags: [rust, cli, changelog]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T15:49:29+09:00" }
---

# Changelog

## Unreleased

Added (ticket 26): the crate.

- `App`, `Program`, `Entry` and `Session`: a program as plain data and its commands.
- `Output`, `View`, `Table` and `plain`: text for people, JSON as the server sent it.
- `CliError` and `Exit`: errors with a hint, and one list of exit codes.
- The commands `login`, `logout`, `status`, `doctor`, `commands` and `completion`.
- `testkit`: `Fake`, a computer for tests, and `check` for all commands of a program.
