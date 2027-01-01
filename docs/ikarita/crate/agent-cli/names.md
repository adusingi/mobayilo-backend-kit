---
type: Part
title: "module agent-cli::names"
description: "Names: of a field on the command line, and of a command in the help."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-cli`](../agent-cli.md) › module `agent-cli::names`

# module `agent-cli::names`

- Kind: module
- Code: [`crates/agent-cli/src/names.rs`](../../../../crates/agent-cli/src/names.rs)

## What it does

> Names: of a field on the command line, and of a command in the help.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `agent-cli::field`](field.md) · approximate · `use` line · [`crates/agent-cli/src/field.rs:11`](../../../../crates/agent-cli/src/field.rs#L11)
- [module `agent-cli::prepared`](prepared.md) · approximate · `use` line · [`crates/agent-cli/src/prepared.rs:11`](../../../../crates/agent-cli/src/prepared.rs#L11)
- [module `agent-cli::view`](view.md) · approximate · `use` line · [`crates/agent-cli/src/view.rs:7`](../../../../crates/agent-cli/src/view.rs#L7)

Indirect: 3 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__agent_cli__field["module field"]
  crate__agent_cli__names["module names"]:::this
  crate__agent_cli__prepared["module prepared"]
  crate__agent_cli__view["module view"]
  crate__agent_cli__field -.-> crate__agent_cli__names
  crate__agent_cli__prepared -.-> crate__agent_cli__names
  crate__agent_cli__view -.-> crate__agent_cli__names
  classDef this stroke-width:3px
```
