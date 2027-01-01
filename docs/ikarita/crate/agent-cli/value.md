---
type: Part
title: "module agent-cli::value"
description: "From the arguments that a person gave to the value of an input field."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-cli`](../agent-cli.md) › module `agent-cli::value`

# module `agent-cli::value`

- Kind: module
- Code: [`crates/agent-cli/src/value.rs`](../../../../crates/agent-cli/src/value.rs)

## What it does

> From the arguments that a person gave to the value of an input field.

## Entry points and pages

None.

## Uses

- [crate `cli-base`](../cli-base.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/value.rs:3`](../../../../crates/agent-cli/src/value.rs#L3)
- [module `agent-cli::field`](field.md) · approximate · `use` line · [`crates/agent-cli/src/value.rs:8`](../../../../crates/agent-cli/src/value.rs#L8)
- [module `agent-cli::scan`](scan.md) · approximate · `use` line · [`crates/agent-cli/src/value.rs:9`](../../../../crates/agent-cli/src/value.rs#L9)
- [module `agent-cli::schema`](schema.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/value.rs:10`](../../../../crates/agent-cli/src/value.rs#L10)

Indirect: 4 more parts, through the parts above.

## Used by

- [module `agent-cli::field`](field.md) · approximate · `use` line · [`crates/agent-cli/src/field.rs:12`](../../../../crates/agent-cli/src/field.rs#L12)

Indirect: 5 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base("crate cli-base · library"):::outside
  crate__agent_cli__field["module field"]
  crate__agent_cli__scan["module scan"]
  crate__agent_cli__schema["module schema"]
  crate__agent_cli__value["module value"]:::this
  crate__agent_cli__field -.-> crate__agent_cli__value
  crate__agent_cli__value -.-> crate__cli_base
  crate__agent_cli__value -.-> crate__agent_cli__field
  crate__agent_cli__value -.-> crate__agent_cli__scan
  crate__agent_cli__value -.-> crate__agent_cli__schema
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
