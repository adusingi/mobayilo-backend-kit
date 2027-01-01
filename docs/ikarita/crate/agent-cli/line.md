---
type: Part
title: "module agent-cli::line"
description: "A tool input as the command line that gives it: for the next page, for the example in the help, and for the question before a dangerous call."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-cli`](../agent-cli.md) › module `agent-cli::line`

# module `agent-cli::line`

- Kind: module
- Code: [`crates/agent-cli/src/line.rs`](../../../../crates/agent-cli/src/line.rs)

## What it does

> A tool input as the command line that gives it: for the next page, for
> the example in the help, and for the question before a dangerous call.

## Entry points and pages

None.

## Uses

- [crate `cli-base`](../cli-base.md) · approximate · 1 relation of a part inside · [`crates/agent-cli/src/line.rs:4`](../../../../crates/agent-cli/src/line.rs#L4)
- [module `agent-cli::field`](field.md) · approximate · `use` line · [`crates/agent-cli/src/line.rs:7`](../../../../crates/agent-cli/src/line.rs#L7)
- [module `agent-cli::schema`](schema.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/line.rs:8`](../../../../crates/agent-cli/src/line.rs#L8)

Indirect: 3 more parts, through the parts above.

## Used by

- [module `agent-cli::field`](field.md) · approximate · path in the code · [`crates/agent-cli/src/field.rs:193`](../../../../crates/agent-cli/src/field.rs#L193)
- [module `agent-cli::prepared`](prepared.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/prepared.rs:13`](../../../../crates/agent-cli/src/prepared.rs#L13)
- [module `agent-cli::view`](view.md) · approximate · `use` line · [`crates/agent-cli/src/view.rs:6`](../../../../crates/agent-cli/src/view.rs#L6)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base("crate cli-base · library"):::outside
  crate__agent_cli__field["module field"]
  crate__agent_cli__line["module line"]:::this
  crate__agent_cli__prepared["module prepared"]
  crate__agent_cli__schema["module schema"]
  crate__agent_cli__view["module view"]
  crate__agent_cli__field -.-> crate__agent_cli__line
  crate__agent_cli__line -.-> crate__cli_base
  crate__agent_cli__line -.-> crate__agent_cli__field
  crate__agent_cli__line -.-> crate__agent_cli__schema
  crate__agent_cli__prepared -.-> crate__agent_cli__line
  crate__agent_cli__view -.-> crate__agent_cli__line
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
