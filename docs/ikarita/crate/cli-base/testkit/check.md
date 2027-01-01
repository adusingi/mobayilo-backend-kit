---
type: Part
title: "module cli-base::testkit::check"
description: "A check of all commands of a program."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `cli-base`](../../cli-base.md) › [module `cli-base::testkit`](../testkit.md) › module `cli-base::testkit::check`

# module `cli-base::testkit::check`

- Kind: module
- Code: [`crates/cli-base/src/testkit/check.rs`](../../../../../crates/cli-base/src/testkit/check.rs)

## What it does

> A check of all commands of a program.

## Entry points and pages

None.

## Uses

- [module `cli-base::entry`](../entry.md) · approximate · `use` line · [`crates/cli-base/src/testkit/check.rs:7`](../../../../../crates/cli-base/src/testkit/check.rs#L7)
- [module `cli-base::program`](../program.md) · approximate · `use` line · [`crates/cli-base/src/testkit/check.rs:8`](../../../../../crates/cli-base/src/testkit/check.rs#L8)
- [module `cli-base::server`](../server.md) · approximate · path in the code · [`crates/cli-base/src/testkit/check.rs:104`](../../../../../crates/cli-base/src/testkit/check.rs#L104)

## Used by

- [crate `agent-cli`](../../agent-cli.md) · approximate · 1 relation of a part inside · [`crates/agent-cli/src/testkit.rs:48`](../../../../../crates/agent-cli/src/testkit.rs#L48)

## Neighbours

```mermaid
flowchart TB
  crate__agent_cli("crate agent-cli · library"):::outside
  crate__cli_base__entry["module entry"]:::outside
  crate__cli_base__program["module program"]:::outside
  crate__cli_base__server["module server"]:::outside
  crate__cli_base__testkit__check["module check"]:::this
  crate__agent_cli -.-> crate__cli_base__testkit__check
  crate__cli_base__testkit__check -.-> crate__cli_base__entry
  crate__cli_base__testkit__check -.-> crate__cli_base__program
  crate__cli_base__testkit__check -.-> crate__cli_base__server
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
