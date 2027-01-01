---
type: Part
title: "module agent-cli::command"
description: "What a product can say about the command of one tool."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-cli`](../agent-cli.md) › module `agent-cli::command`

# module `agent-cli::command`

- Kind: module
- Code: [`crates/agent-cli/src/command.rs`](../../../../crates/agent-cli/src/command.rs)

## What it does

> What a product can say about the command of one tool.

## Entry points and pages

None.

## Uses

- [crate `cli-base`](../cli-base.md) · approximate · `use` line · [`crates/agent-cli/src/command.rs:3`](../../../../crates/agent-cli/src/command.rs#L3)

## Used by

- [module `agent-cli::field`](field.md) · approximate · `use` line · [`crates/agent-cli/src/field.rs:10`](../../../../crates/agent-cli/src/field.rs#L10)
- [module `agent-cli::mistakes`](mistakes.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/mistakes.rs:6`](../../../../crates/agent-cli/src/mistakes.rs#L6)
- [module `agent-cli::prepared`](prepared.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/prepared.rs:9`](../../../../crates/agent-cli/src/prepared.rs#L9)
- [module `agent-cli::testkit`](testkit.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/testkit.rs:7`](../../../../crates/agent-cli/src/testkit.rs#L7)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base("crate cli-base · library"):::outside
  crate__agent_cli__command["module command"]:::this
  crate__agent_cli__field["module field"]
  crate__agent_cli__mistakes["module mistakes"]
  crate__agent_cli__prepared["module prepared"]
  crate__agent_cli__testkit["module testkit"]
  crate__agent_cli__command -.-> crate__cli_base
  crate__agent_cli__field -.-> crate__agent_cli__command
  crate__agent_cli__mistakes -.-> crate__agent_cli__command
  crate__agent_cli__prepared -.-> crate__agent_cli__command
  crate__agent_cli__testkit -.-> crate__agent_cli__command
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
