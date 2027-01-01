---
type: Part
title: "module cli-base::table"
description: "Tables: headers and spaces only, one record on each line."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `cli-base`](../cli-base.md) › module `cli-base::table`

# module `cli-base::table`

- Kind: module
- Code: [`crates/cli-base/src/table.rs`](../../../../crates/cli-base/src/table.rs)

## What it does

> Tables: headers and spaces only, one record on each line.

## Entry points and pages

None.

## Uses

- [module `cli-base::output`](output.md) · approximate · `use` line · [`crates/cli-base/src/table.rs:5`](../../../../crates/cli-base/src/table.rs#L5)
- [module `cli-base::plain`](plain.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/table.rs:6`](../../../../crates/cli-base/src/table.rs#L6)

Indirect: 5 more parts, through the parts above.

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base__output["module output"]
  crate__cli_base__plain["module plain"]
  crate__cli_base__table["module table"]:::this
  crate__cli_base__table -.-> crate__cli_base__output
  crate__cli_base__table -.-> crate__cli_base__plain
  classDef this stroke-width:3px
```
