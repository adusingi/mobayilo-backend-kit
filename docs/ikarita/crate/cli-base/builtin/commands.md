---
type: Part
title: "module cli-base::builtin::commands"
description: "`commands`: the whole program in one call, for an agent."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `cli-base`](../../cli-base.md) › [module `cli-base::builtin`](../builtin.md) › module `cli-base::builtin::commands`

# module `cli-base::builtin::commands`

- Kind: module
- Code: [`crates/cli-base/src/builtin/commands.rs`](../../../../../crates/cli-base/src/builtin/commands.rs)

## What it does

> `commands`: the whole program in one call, for an agent.

## Entry points and pages

None.

## Uses

- [module `cli-base::app`](../app.md) · approximate · `use` line · [`crates/cli-base/src/builtin/commands.rs:8`](../../../../../crates/cli-base/src/builtin/commands.rs#L8)
- [module `cli-base::entry`](../entry.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/builtin/commands.rs:9`](../../../../../crates/cli-base/src/builtin/commands.rs#L9)
- [module `cli-base::error`](../error.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/builtin/commands.rs:10`](../../../../../crates/cli-base/src/builtin/commands.rs#L10)
- [module `cli-base::output`](../output.md) · approximate · `use` line · [`crates/cli-base/src/builtin/commands.rs:11`](../../../../../crates/cli-base/src/builtin/commands.rs#L11)
- [module `cli-base::program`](../program.md) · approximate · `use` line · [`crates/cli-base/src/builtin/commands.rs:12`](../../../../../crates/cli-base/src/builtin/commands.rs#L12)

Indirect: 1 more part, through the parts above.

## Used by

- [module `cli-base::program`](../program.md) · approximate · path in the code · [`crates/cli-base/src/program.rs:133`](../../../../../crates/cli-base/src/program.rs#L133)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base__app["module app"]:::outside
  crate__cli_base__builtin__commands["module commands"]:::this
  crate__cli_base__entry["module entry"]:::outside
  crate__cli_base__error["module error"]:::outside
  crate__cli_base__output["module output"]:::outside
  crate__cli_base__program["module program"]:::outside
  crate__cli_base__builtin__commands -.-> crate__cli_base__app
  crate__cli_base__builtin__commands -.-> crate__cli_base__entry
  crate__cli_base__builtin__commands -.-> crate__cli_base__error
  crate__cli_base__builtin__commands -.-> crate__cli_base__output
  crate__cli_base__builtin__commands -.-> crate__cli_base__program
  crate__cli_base__program -.-> crate__cli_base__builtin__commands
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
