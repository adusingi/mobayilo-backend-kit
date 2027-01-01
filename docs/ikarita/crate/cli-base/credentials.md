---
type: Part
title: "module cli-base::credentials"
description: "The token of a run: where it comes from, and how to repair it."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `cli-base`](../cli-base.md) › module `cli-base::credentials`

# module `cli-base::credentials`

- Kind: module
- Code: [`crates/cli-base/src/credentials.rs`](../../../../crates/cli-base/src/credentials.rs)

## What it does

> The token of a run: where it comes from, and how to repair it.

## Entry points and pages

None.

## Uses

- [module `cli-base::error`](error.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/credentials.rs:3`](../../../../crates/cli-base/src/credentials.rs#L3)
- [module `cli-base::session`](session.md) · approximate · `use` line · [`crates/cli-base/src/credentials.rs:4`](../../../../crates/cli-base/src/credentials.rs#L4)
- [module `cli-base::token`](token.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/credentials.rs:5`](../../../../crates/cli-base/src/credentials.rs#L5)

Indirect: 8 more parts, through the parts above.

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base__credentials["module credentials"]:::this
  crate__cli_base__error["module error"]
  crate__cli_base__session["module session"]
  crate__cli_base__token["module token"]
  crate__cli_base__credentials -.-> crate__cli_base__error
  crate__cli_base__credentials -.-> crate__cli_base__session
  crate__cli_base__credentials -.-> crate__cli_base__token
  classDef this stroke-width:3px
```
