---
type: Part
title: "module agent-cli::view"
description: "The text for people when a tool has no view of its own."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-cli`](../agent-cli.md) › module `agent-cli::view`

# module `agent-cli::view`

- Kind: module
- Code: [`crates/agent-cli/src/view.rs`](../../../../crates/agent-cli/src/view.rs)

## What it does

> The text for people when a tool has no view of its own.

## Entry points and pages

None.

## Uses

- [crate `cli-base`](../cli-base.md) · approximate · `use` line, path in the code, and 1 relation of a part inside · [`crates/agent-cli/src/view.rs:5`](../../../../crates/agent-cli/src/view.rs#L5)
- [module `agent-cli::line`](line.md) · approximate · `use` line · [`crates/agent-cli/src/view.rs:8`](../../../../crates/agent-cli/src/view.rs#L8)
- [module `agent-cli::names`](names.md) · approximate · `use` line · [`crates/agent-cli/src/view.rs:9`](../../../../crates/agent-cli/src/view.rs#L9)
- [module `agent-cli::scan`](scan.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/view.rs:10`](../../../../crates/agent-cli/src/view.rs#L10)

Indirect: 5 more parts, through the parts above.

## Used by

- [module `agent-cli::prepared`](prepared.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/prepared.rs:13`](../../../../crates/agent-cli/src/prepared.rs#L13)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base("crate cli-base · library"):::outside
  crate__agent_cli__line["module line"]
  crate__agent_cli__names["module names"]
  crate__agent_cli__prepared["module prepared"]
  crate__agent_cli__scan["module scan"]
  crate__agent_cli__view["module view"]:::this
  crate__agent_cli__prepared -.-> crate__agent_cli__view
  crate__agent_cli__view -.-> crate__cli_base
  crate__agent_cli__view -.-> crate__agent_cli__line
  crate__agent_cli__view -.-> crate__agent_cli__names
  crate__agent_cli__view -.-> crate__agent_cli__scan
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
