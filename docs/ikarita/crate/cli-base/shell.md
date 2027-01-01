---
type: Part
title: "module cli-base::shell"
description: "A value as one word of a command line that a person can copy."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `cli-base`](../cli-base.md) › module `cli-base::shell`

# module `cli-base::shell`

- Kind: module
- Code: [`crates/cli-base/src/shell.rs`](../../../../crates/cli-base/src/shell.rs)

## What it does

> A value as one word of a command line that a person can copy.

## Entry points and pages

None.

## Uses

- [module `cli-base::plain`](plain.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/shell.rs:3`](../../../../crates/cli-base/src/shell.rs#L3)

## Used by

- [module `cli-base::usage`](usage.md) · approximate · `use` line · [`crates/cli-base/src/usage.rs:14`](../../../../crates/cli-base/src/usage.rs#L14)

Indirect: 5 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base__plain["module plain"]
  crate__cli_base__shell["module shell"]:::this
  crate__cli_base__usage["module usage"]
  crate__cli_base__shell -.-> crate__cli_base__plain
  crate__cli_base__usage -.-> crate__cli_base__shell
  classDef this stroke-width:3px
```
