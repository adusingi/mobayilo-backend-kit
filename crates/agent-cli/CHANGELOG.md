---
type: Changelog
title: agent-cli changelog
description: Changes of the agent-cli crate, newest first.
tags: [rust, cli, agents, changelog]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T16:09:57+09:00" }
---

# Changelog

## Unreleased

Added (ticket 27): the crate.

- `add_tools`: one command for each tool of an `agent-surface` registry, in a `cli-base` program.
- `ToolCommand` and `Paging`: optional plain data for the command of one tool.
- `call` and `dry_run`: a tool call for a command that a product writes by hand.
- `testkit::check`: the commands against the registry.
