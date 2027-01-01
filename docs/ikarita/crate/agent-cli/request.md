---
type: Part
title: "module agent-cli::request"
description: "From a tool input to one call of the server."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `agent-cli`](../agent-cli.md) › module `agent-cli::request`

# module `agent-cli::request`

- Kind: module
- Code: [`crates/agent-cli/src/request.rs`](../../../../crates/agent-cli/src/request.rs)

## What it does

> From a tool input to one call of the server.

## Entry points and pages

None.

## Uses

- [crate `agent-surface`](../agent-surface.md) · approximate · `use` line, path in the code, and 1 relation of a part inside · [`crates/agent-cli/src/request.rs:4`](../../../../crates/agent-cli/src/request.rs#L4)
- [crate `cli-base`](../cli-base.md) · approximate · `use` line, path in the code · [`crates/agent-cli/src/request.rs:5`](../../../../crates/agent-cli/src/request.rs#L5)

## Used by

- [module `agent-cli::prepared`](prepared.md) · approximate · `use` line · [`crates/agent-cli/src/prepared.rs:12`](../../../../crates/agent-cli/src/prepared.rs#L12)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__agent_surface("crate agent-surface · library"):::outside
  crate__cli_base("crate cli-base · library"):::outside
  crate__agent_cli__prepared["module prepared"]
  crate__agent_cli__request["module request"]:::this
  crate__agent_cli__prepared -.-> crate__agent_cli__request
  crate__agent_cli__request -.-> crate__agent_surface
  crate__agent_cli__request -.-> crate__cli_base
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
