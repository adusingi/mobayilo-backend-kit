---
type: Changelog
title: agent-cli changelog
description: Changes of the agent-cli crate, newest first.
tags: [rust, cli, agents, changelog]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T19:21:52+09:00" }
---

# Changelog

## 0.7.0 — 2027-01-01

Added (ticket 27): the crate.

- `add_tools`: one command for each tool of an `agent-surface` registry, in a `cli-base` program.
- `ToolCommand` and `Paging`: optional plain data for the command of one tool.
- `call` and `dry_run`: a tool call for a command that a product writes by hand.
- `testkit::check`: the commands against the registry.

Changed before the first release (review 31):

- A tool that a command cannot call completely has no command, and the check names the reason.
- Digits are an id and all else is a slug. `007` is an error.
- A required field that can be `null` has a `--clear-` flag. A list with `null` in it is JSON text.
- A number, and JSON text, that would change when it is sent is an error. A cursor that changed, or is longer than
  4,096 bytes, gives no command.
- The check of the token comes before the question of a dangerous tool.
- The view of an answer with many fields takes no long time.
