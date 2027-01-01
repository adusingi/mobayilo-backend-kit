---
type: Part
title: "module cli-base::plain"
description: "Text of other people as plain text for a terminal: no control character and no direction mark, and one line stays one line."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `cli-base`](../cli-base.md) › module `cli-base::plain`

# module `cli-base::plain`

- Kind: module
- Code: [`crates/cli-base/src/plain.rs`](../../../../crates/cli-base/src/plain.rs)

## What it does

> Text of other people as plain text for a terminal: no control character
> and no direction mark, and one line stays one line.
>
> [`Output`](crate::Output) uses these functions for all text for people.
> `--json` keeps the value and only writes such characters as `\uXXXX`.

## Entry points and pages

None.

## Uses

None.

## Used by

- [crate `agent-cli`](../agent-cli.md) · approximate · 1 relation of a part inside · [`crates/agent-cli/src/line.rs:4`](../../../../crates/agent-cli/src/line.rs#L4)
- [module `cli-base::builtin`](builtin.md) · approximate · 1 relation of a part inside · [`crates/cli-base/src/builtin/probe.rs:8`](../../../../crates/cli-base/src/builtin/probe.rs#L8)
- [module `cli-base::output`](output.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/output.rs:13`](../../../../crates/cli-base/src/output.rs#L13)
- [module `cli-base::session`](session.md) · approximate · path in the code · [`crates/cli-base/src/session.rs:247`](../../../../crates/cli-base/src/session.rs#L247)
- [module `cli-base::table`](table.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/table.rs:6`](../../../../crates/cli-base/src/table.rs#L6)

Indirect: 6 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__agent_cli("crate agent-cli · library"):::outside
  crate__cli_base__builtin["module builtin"]
  crate__cli_base__output["module output"]
  crate__cli_base__plain["module plain"]:::this
  crate__cli_base__session["module session"]
  crate__cli_base__table["module table"]
  crate__agent_cli -.-> crate__cli_base__plain
  crate__cli_base__builtin -.-> crate__cli_base__plain
  crate__cli_base__output -.-> crate__cli_base__plain
  crate__cli_base__session -.-> crate__cli_base__plain
  crate__cli_base__table -.-> crate__cli_base__plain
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
