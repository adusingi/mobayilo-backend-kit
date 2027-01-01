---
type: Part
title: "module cli-base::help"
description: "The text after the list of commands in the help of the program."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `cli-base`](../cli-base.md) › module `cli-base::help`

# module `cli-base::help`

- Kind: module
- Code: [`crates/cli-base/src/help.rs`](../../../../crates/cli-base/src/help.rs)

## What it does

> The text after the list of commands in the help of the program.

## Entry points and pages

None.

## Uses

- [module `cli-base::error`](error.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/help.rs:3`](../../../../crates/cli-base/src/help.rs#L3)
- [module `cli-base::program`](program.md) · approximate · `use` line · [`crates/cli-base/src/help.rs:4`](../../../../crates/cli-base/src/help.rs#L4)

Indirect: 12 more parts, through the parts above.

## Used by

- [module `cli-base::program`](program.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/program.rs:16`](../../../../crates/cli-base/src/program.rs#L16)

Indirect: 4 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base__error["module error"]
  crate__cli_base__help["module help"]:::this
  crate__cli_base__program["module program"]
  crate__cli_base__help -.-> crate__cli_base__error
  crate__cli_base__help -.-> crate__cli_base__program
  crate__cli_base__program -.-> crate__cli_base__help
  classDef this stroke-width:3px
```
