---
type: Part
title: "module agent-cli::schema"
description: "What a JSON Schema says about one value of the command line."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-cli`](../agent-cli.md) › module `agent-cli::schema`

# module `agent-cli::schema`

- Kind: module
- Code: [`crates/agent-cli/src/schema.rs`](../../../../crates/agent-cli/src/schema.rs)

## What it does

> What a JSON Schema says about one value of the command line.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `agent-cli::field`](field.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/field.rs:11`](../../../../crates/agent-cli/src/field.rs#L11)
- [module `agent-cli::line`](line.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/line.rs:8`](../../../../crates/agent-cli/src/line.rs#L8)
- [module `agent-cli::mistakes`](mistakes.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/mistakes.rs:13`](../../../../crates/agent-cli/src/mistakes.rs#L13)
- [module `agent-cli::testkit`](testkit.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/testkit.rs:9`](../../../../crates/agent-cli/src/testkit.rs#L9)
- [module `agent-cli::value`](value.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/value.rs:10`](../../../../crates/agent-cli/src/value.rs#L10)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__agent_cli__field["module field"]
  crate__agent_cli__line["module line"]
  crate__agent_cli__mistakes["module mistakes"]
  crate__agent_cli__schema["module schema"]:::this
  crate__agent_cli__testkit["module testkit"]
  crate__agent_cli__value["module value"]
  crate__agent_cli__field -.-> crate__agent_cli__schema
  crate__agent_cli__line -.-> crate__agent_cli__schema
  crate__agent_cli__mistakes -.-> crate__agent_cli__schema
  crate__agent_cli__testkit -.-> crate__agent_cli__schema
  crate__agent_cli__value -.-> crate__agent_cli__schema
  classDef this stroke-width:3px
```
