---
type: Part
title: "module cli-base::testkit::fake"
description: "A computer that is not real: it has only what the test gives it, and it keeps what the program prints."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `cli-base`](../../cli-base.md) › [module `cli-base::testkit`](../testkit.md) › module `cli-base::testkit::fake`

# module `cli-base::testkit::fake`

- Kind: module
- Code: [`crates/cli-base/src/testkit/fake.rs`](../../../../../crates/cli-base/src/testkit/fake.rs)

## What it does

> A computer that is not real: it has only what the test gives it, and it
> keeps what the program prints.

## Entry points and pages

None.

## Uses

- [module `cli-base::error`](../error.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/testkit/fake.rs:11`](../../../../../crates/cli-base/src/testkit/fake.rs#L11)
- [module `cli-base::machine`](../machine.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/testkit/fake.rs:12`](../../../../../crates/cli-base/src/testkit/fake.rs#L12)
- [module `cli-base::program`](../program.md) · approximate · `use` line · [`crates/cli-base/src/testkit/fake.rs:13`](../../../../../crates/cli-base/src/testkit/fake.rs#L13)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base__error["module error"]:::outside
  crate__cli_base__machine["module machine"]:::outside
  crate__cli_base__program["module program"]:::outside
  crate__cli_base__testkit__fake["module fake"]:::this
  crate__cli_base__testkit__fake -.-> crate__cli_base__error
  crate__cli_base__testkit__fake -.-> crate__cli_base__machine
  crate__cli_base__testkit__fake -.-> crate__cli_base__program
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
