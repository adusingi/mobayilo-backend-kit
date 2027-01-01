---
type: Part
title: "module cli-base::token"
description: "A token: its shape, and the one way to show it."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `cli-base`](../cli-base.md) › module `cli-base::token`

# module `cli-base::token`

- Kind: module
- Code: [`crates/cli-base/src/token.rs`](../../../../crates/cli-base/src/token.rs)

## What it does

> A token: its shape, and the one way to show it.

## Entry points and pages

None.

## Uses

- [module `cli-base::plain`](plain.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/token.rs:5`](../../../../crates/cli-base/src/token.rs#L5)

## Used by

- [module `cli-base::builtin`](builtin.md) · approximate · 4 relations of parts inside · [`crates/cli-base/src/builtin/doctor.rs:10`](../../../../crates/cli-base/src/builtin/doctor.rs#L10)
- [module `cli-base::client`](client.md) · approximate · `use` line · [`crates/cli-base/src/client.rs:17`](../../../../crates/cli-base/src/client.rs#L17)
- [module `cli-base::error`](error.md) · approximate · `use` line · [`crates/cli-base/src/error.rs:6`](../../../../crates/cli-base/src/error.rs#L6)
- [module `cli-base::output`](output.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/output.rs:13`](../../../../crates/cli-base/src/output.rs#L13)
- [module `cli-base::session`](session.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/session.rs:14`](../../../../crates/cli-base/src/session.rs#L14)

Indirect: 10 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base__builtin["module builtin"]
  crate__cli_base__client["module client"]
  crate__cli_base__error["module error"]
  crate__cli_base__output["module output"]
  crate__cli_base__plain["module plain"]
  crate__cli_base__session["module session"]
  crate__cli_base__token["module token"]:::this
  crate__cli_base__builtin -.-> crate__cli_base__token
  crate__cli_base__client -.-> crate__cli_base__token
  crate__cli_base__error -.-> crate__cli_base__token
  crate__cli_base__output -.-> crate__cli_base__token
  crate__cli_base__session -.-> crate__cli_base__token
  crate__cli_base__token -.-> crate__cli_base__plain
  classDef this stroke-width:3px
```
