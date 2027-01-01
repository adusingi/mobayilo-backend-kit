---
type: Part
title: "module agent-cli::mistakes"
description: "Mistakes in the data of the product."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-cli`](../agent-cli.md) › module `agent-cli::mistakes`

# module `agent-cli::mistakes`

- Kind: module
- Code: [`crates/agent-cli/src/mistakes.rs`](../../../../crates/agent-cli/src/mistakes.rs)

## What it does

> Mistakes in the data of the product. [`add_tools`](crate::add_tools)
> makes no command for a tool that has one, and `testkit::check` names them.

## Entry points and pages

None.

## Uses

- [crate `cli-base`](../cli-base.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/mistakes.rs:4`](../../../../crates/agent-cli/src/mistakes.rs#L4)
- [module `agent-cli::command`](command.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/mistakes.rs:6`](../../../../crates/agent-cli/src/mistakes.rs#L6)
- [module `agent-cli::field`](field.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/mistakes.rs:7`](../../../../crates/agent-cli/src/mistakes.rs#L7)
- [module `agent-cli::prepared`](prepared.md) · approximate · `use` line · [`crates/agent-cli/src/mistakes.rs:8`](../../../../crates/agent-cli/src/mistakes.rs#L8)
- [module `agent-cli::schema`](schema.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/mistakes.rs:9`](../../../../crates/agent-cli/src/mistakes.rs#L9)

Indirect: 5 more parts, through the parts above.

## Used by

- [module `agent-cli::testkit`](testkit.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/testkit.rs:9`](../../../../crates/agent-cli/src/testkit.rs#L9)

## Neighbours

```mermaid
flowchart TB
  crate__cli_base("crate cli-base · library"):::outside
  crate__agent_cli__command["module command"]
  crate__agent_cli__field["module field"]
  crate__agent_cli__mistakes["module mistakes"]:::this
  crate__agent_cli__prepared["module prepared"]
  crate__agent_cli__schema["module schema"]
  crate__agent_cli__testkit["module testkit"]
  crate__agent_cli__mistakes -.-> crate__cli_base
  crate__agent_cli__mistakes -.-> crate__agent_cli__command
  crate__agent_cli__mistakes -.-> crate__agent_cli__field
  crate__agent_cli__mistakes -.-> crate__agent_cli__prepared
  crate__agent_cli__mistakes -.-> crate__agent_cli__schema
  crate__agent_cli__testkit -.-> crate__agent_cli__mistakes
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
