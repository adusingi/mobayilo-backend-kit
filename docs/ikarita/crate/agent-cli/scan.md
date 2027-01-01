---
type: Part
title: "module agent-cli::scan"
description: "What a JSON parser does not tell: the order of the names in an object, and the numbers as they were written."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-cli`](../agent-cli.md) › module `agent-cli::scan`

# module `agent-cli::scan`

- Kind: module
- Code: [`crates/agent-cli/src/scan.rs`](../../../../crates/agent-cli/src/scan.rs)

## What it does

> What a JSON parser does not tell: the order of the names in an object, and
> the numbers as they were written.

## Entry points and pages

None.

## Uses

- [crate `cli-base`](../cli-base.md) · approximate · 1 relation of a part inside · [`crates/agent-cli/src/scan.rs:6`](../../../../crates/agent-cli/src/scan.rs#L6)

## Used by

- [module `agent-cli::field`](field.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/field.rs:10`](../../../../crates/agent-cli/src/field.rs#L10)
- [module `agent-cli::value`](value.md) · approximate · `use` line · [`crates/agent-cli/src/value.rs:9`](../../../../crates/agent-cli/src/value.rs#L9)
- [module `agent-cli::view`](view.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/view.rs:10`](../../../../crates/agent-cli/src/view.rs#L10)

Indirect: 4 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base("crate cli-base · library"):::outside
  crate__agent_cli__field["module field"]
  crate__agent_cli__scan["module scan"]:::this
  crate__agent_cli__value["module value"]
  crate__agent_cli__view["module view"]
  crate__agent_cli__field -.-> crate__agent_cli__scan
  crate__agent_cli__scan -.-> crate__cli_base
  crate__agent_cli__value -.-> crate__agent_cli__scan
  crate__agent_cli__view -.-> crate__agent_cli__scan
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
