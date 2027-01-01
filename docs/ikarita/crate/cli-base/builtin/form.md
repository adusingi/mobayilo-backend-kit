---
type: Part
title: "module cli-base::builtin::form"
description: "How a command and its arguments are written, for an agent that reads `commands --json`."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `cli-base`](../../cli-base.md) › [module `cli-base::builtin`](../builtin.md) › module `cli-base::builtin::form`

# module `cli-base::builtin::form`

- Kind: module
- Code: [`crates/cli-base/src/builtin/form.rs`](../../../../../crates/cli-base/src/builtin/form.rs)

## What it does

> How a command and its arguments are written, for an agent that reads
> `commands --json`.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `cli-base::builtin::commands`](commands.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/builtin/commands.rs:6`](../../../../../crates/cli-base/src/builtin/commands.rs#L6)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base__builtin__commands["module commands"]
  crate__cli_base__builtin__form["module form"]:::this
  crate__cli_base__builtin__commands -.-> crate__cli_base__builtin__form
  classDef this stroke-width:3px
```
