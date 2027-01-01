---
type: Part
title: "module cli-base::output"
description: "Where data and messages go, and in which form."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `cli-base`](../cli-base.md) › module `cli-base::output`

# module `cli-base::output`

- Kind: module
- Code: [`crates/cli-base/src/output.rs`](../../../../crates/cli-base/src/output.rs)

## What it does

> Where data and messages go, and in which form.
>
> Data goes to standard output, all the rest to standard error.

## Entry points and pages

None.

## Uses

- [module `cli-base::app`](app.md) · approximate · `use` line · [`crates/cli-base/src/output.rs:10`](../../../../crates/cli-base/src/output.rs#L10)
- [module `cli-base::error`](error.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/output.rs:11`](../../../../crates/cli-base/src/output.rs#L11)
- [module `cli-base::machine`](machine.md) · approximate · `use` line · [`crates/cli-base/src/output.rs:12`](../../../../crates/cli-base/src/output.rs#L12)
- [module `cli-base::plain`](plain.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/output.rs:13`](../../../../crates/cli-base/src/output.rs#L13)
- [module `cli-base::token`](token.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/output.rs:13`](../../../../crates/cli-base/src/output.rs#L13)

Indirect: 1 more part, through the parts above.

## Used by

- [module `cli-base::builtin`](builtin.md) · approximate · 2 relations of parts inside · [`crates/cli-base/src/builtin/commands.rs:11`](../../../../crates/cli-base/src/builtin/commands.rs#L11)
- [module `cli-base::client`](client.md) · approximate · `use` line · [`crates/cli-base/src/client.rs:16`](../../../../crates/cli-base/src/client.rs#L16)
- [module `cli-base::program`](program.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/program.rs:14`](../../../../crates/cli-base/src/program.rs#L14)
- [module `cli-base::session`](session.md) · approximate · `use` line · [`crates/cli-base/src/session.rs:12`](../../../../crates/cli-base/src/session.rs#L12)
- [module `cli-base::table`](table.md) · approximate · `use` line · [`crates/cli-base/src/table.rs:5`](../../../../crates/cli-base/src/table.rs#L5)

Indirect: 5 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base__app["module app"]
  crate__cli_base__builtin["module builtin"]
  crate__cli_base__client["module client"]
  crate__cli_base__error["module error"]
  crate__cli_base__machine["module machine"]
  crate__cli_base__output["module output"]:::this
  crate__cli_base__plain["module plain"]
  crate__cli_base__program["module program"]
  crate__cli_base__session["module session"]
  crate__cli_base__table["module table"]
  crate__cli_base__token["module token"]
  crate__cli_base__builtin -.-> crate__cli_base__output
  crate__cli_base__client -.-> crate__cli_base__output
  crate__cli_base__output -.-> crate__cli_base__app
  crate__cli_base__output -.-> crate__cli_base__error
  crate__cli_base__output -.-> crate__cli_base__machine
  crate__cli_base__output -.-> crate__cli_base__plain
  crate__cli_base__output -.-> crate__cli_base__token
  crate__cli_base__program -.-> crate__cli_base__output
  crate__cli_base__session -.-> crate__cli_base__output
  crate__cli_base__table -.-> crate__cli_base__output
  classDef this stroke-width:3px
```
