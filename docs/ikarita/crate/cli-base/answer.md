---
type: Part
title: "module cli-base::answer"
description: "The answer of a server: the `success` envelope, and what a refusal means."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `cli-base`](../cli-base.md) › module `cli-base::answer`

# module `cli-base::answer`

- Kind: module
- Code: [`crates/cli-base/src/answer.rs`](../../../../crates/cli-base/src/answer.rs)

## What it does

> The answer of a server: the `success` envelope, and what a refusal means.

## Entry points and pages

None.

## Uses

- [module `cli-base::error`](error.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/answer.rs:6`](../../../../crates/cli-base/src/answer.rs#L6)
- [module `cli-base::plain`](plain.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/answer.rs:7`](../../../../crates/cli-base/src/answer.rs#L7)

Indirect: 1 more part, through the parts above.

## Used by

- [module `cli-base::client`](client.md) · approximate · `use` line · [`crates/cli-base/src/client.rs:11`](../../../../crates/cli-base/src/client.rs#L11)

Indirect: 9 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base__answer["module answer"]:::this
  crate__cli_base__client["module client"]
  crate__cli_base__error["module error"]
  crate__cli_base__plain["module plain"]
  crate__cli_base__answer -.-> crate__cli_base__error
  crate__cli_base__answer -.-> crate__cli_base__plain
  crate__cli_base__client -.-> crate__cli_base__answer
  classDef this stroke-width:3px
```
