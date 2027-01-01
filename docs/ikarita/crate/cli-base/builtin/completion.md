---
type: Part
title: "module cli-base::builtin::completion"
description: "`completion`: the script that lets a shell complete the commands."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `cli-base`](../../cli-base.md) › [module `cli-base::builtin`](../builtin.md) › module `cli-base::builtin::completion`

# module `cli-base::builtin::completion`

- Kind: module
- Code: [`crates/cli-base/src/builtin/completion.rs`](../../../../../crates/cli-base/src/builtin/completion.rs)

## What it does

> `completion`: the script that lets a shell complete the commands.

## Entry points and pages

None.

## Uses

- [module `cli-base::app`](../app.md) · approximate · `use` line · [`crates/cli-base/src/builtin/completion.rs:7`](../../../../../crates/cli-base/src/builtin/completion.rs#L7)
- [module `cli-base::entry`](../entry.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/builtin/completion.rs:8`](../../../../../crates/cli-base/src/builtin/completion.rs#L8)
- [module `cli-base::error`](../error.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/builtin/completion.rs:9`](../../../../../crates/cli-base/src/builtin/completion.rs#L9)
- [module `cli-base::output`](../output.md) · approximate · `use` line · [`crates/cli-base/src/builtin/completion.rs:10`](../../../../../crates/cli-base/src/builtin/completion.rs#L10)
- [module `cli-base::program`](../program.md) · approximate · `use` line · [`crates/cli-base/src/builtin/completion.rs:11`](../../../../../crates/cli-base/src/builtin/completion.rs#L11)

Indirect: 2 more parts, through the parts above.

## Used by

- [module `cli-base::program`](../program.md) · approximate · path in the code · [`crates/cli-base/src/program.rs:134`](../../../../../crates/cli-base/src/program.rs#L134)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base__app["module app"]:::outside
  crate__cli_base__builtin__completion["module completion"]:::this
  crate__cli_base__entry["module entry"]:::outside
  crate__cli_base__error["module error"]:::outside
  crate__cli_base__output["module output"]:::outside
  crate__cli_base__program["module program"]:::outside
  crate__cli_base__builtin__completion -.-> crate__cli_base__app
  crate__cli_base__builtin__completion -.-> crate__cli_base__entry
  crate__cli_base__builtin__completion -.-> crate__cli_base__error
  crate__cli_base__builtin__completion -.-> crate__cli_base__output
  crate__cli_base__builtin__completion -.-> crate__cli_base__program
  crate__cli_base__program -.-> crate__cli_base__builtin__completion
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
