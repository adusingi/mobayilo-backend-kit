---
type: Part
title: "module cli-base::entry"
description: "One command: its words, its help, its arguments and its function."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `cli-base`](../cli-base.md) › module `cli-base::entry`

# module `cli-base::entry`

- Kind: module
- Code: [`crates/cli-base/src/entry.rs`](../../../../crates/cli-base/src/entry.rs)

## What it does

> One command: its words, its help, its arguments and its function.

## Entry points and pages

None.

## Uses

- [module `cli-base::error`](error.md) · approximate · `use` line · [`crates/cli-base/src/entry.rs:6`](../../../../crates/cli-base/src/entry.rs#L6)
- [module `cli-base::session`](session.md) · approximate · `use` line · [`crates/cli-base/src/entry.rs:7`](../../../../crates/cli-base/src/entry.rs#L7)

Indirect: 9 more parts, through the parts above.

## Used by

- [module `cli-base::builtin`](builtin.md) · approximate · `use` line, and 5 relations of parts inside · [`crates/cli-base/src/builtin/mod.rs:12`](../../../../crates/cli-base/src/builtin/mod.rs#L12)
- [module `cli-base::program`](program.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/program.rs:11`](../../../../crates/cli-base/src/program.rs#L11)
- [module `cli-base::testkit`](testkit.md) · approximate · 1 relation of a part inside · [`crates/cli-base/src/testkit/check.rs:7`](../../../../crates/cli-base/src/testkit/check.rs#L7)

Indirect: 3 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base__builtin["module builtin"]
  crate__cli_base__entry["module entry"]:::this
  crate__cli_base__error["module error"]
  crate__cli_base__program["module program"]
  crate__cli_base__session["module session"]
  crate__cli_base__testkit["module testkit"]
  crate__cli_base__builtin -.-> crate__cli_base__entry
  crate__cli_base__entry -.-> crate__cli_base__error
  crate__cli_base__entry -.-> crate__cli_base__session
  crate__cli_base__program -.-> crate__cli_base__entry
  crate__cli_base__testkit -.-> crate__cli_base__entry
  classDef this stroke-width:3px
```
