---
type: Part
title: "module cli-base::usage"
description: "Errors of the command line: the message of `clap` in our form, with a hint that the person or the agent can use at once."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `cli-base`](../cli-base.md) › module `cli-base::usage`

# module `cli-base::usage`

- Kind: module
- Code: [`crates/cli-base/src/usage.rs`](../../../../crates/cli-base/src/usage.rs)

## What it does

> Errors of the command line: the message of `clap` in our form, with a hint
> that the person or the agent can use at once.

## Entry points and pages

None.

## Uses

- [module `cli-base::app`](app.md) · approximate · `use` line · [`crates/cli-base/src/usage.rs:10`](../../../../crates/cli-base/src/usage.rs#L10)
- [module `cli-base::error`](error.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/usage.rs:11`](../../../../crates/cli-base/src/usage.rs#L11)
- [module `cli-base::plain`](plain.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/usage.rs:12`](../../../../crates/cli-base/src/usage.rs#L12)
- [module `cli-base::program`](program.md) · approximate · `use` line · [`crates/cli-base/src/usage.rs:13`](../../../../crates/cli-base/src/usage.rs#L13)
- [module `cli-base::shell`](shell.md) · approximate · `use` line · [`crates/cli-base/src/usage.rs:14`](../../../../crates/cli-base/src/usage.rs#L14)

Indirect: 11 more parts, through the parts above.

## Used by

- [module `cli-base::program`](program.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/program.rs:16`](../../../../crates/cli-base/src/program.rs#L16)

Indirect: 4 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base__app["module app"]
  crate__cli_base__error["module error"]
  crate__cli_base__plain["module plain"]
  crate__cli_base__program["module program"]
  crate__cli_base__shell["module shell"]
  crate__cli_base__usage["module usage"]:::this
  crate__cli_base__program -.-> crate__cli_base__usage
  crate__cli_base__usage -.-> crate__cli_base__app
  crate__cli_base__usage -.-> crate__cli_base__error
  crate__cli_base__usage -.-> crate__cli_base__plain
  crate__cli_base__usage -.-> crate__cli_base__program
  crate__cli_base__usage -.-> crate__cli_base__shell
  classDef this stroke-width:3px
```
