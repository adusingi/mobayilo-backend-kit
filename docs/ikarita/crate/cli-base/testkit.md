---
type: Part
title: "module cli-base::testkit"
description: "For the tests of a program (feature `testkit`): a computer that is not real, and a check of all commands."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `cli-base`](../cli-base.md) › module `cli-base::testkit`

# module `cli-base::testkit`

- Kind: module
- Code: [`crates/cli-base/src/testkit/mod.rs`](../../../../crates/cli-base/src/testkit/mod.rs)

## What it does

> For the tests of a program (feature `testkit`): a computer that is not
> real, and a check of all commands.
>
> ```ignore
> #[test]
> fn the_commands_are_correct() {
>     cli_base::testkit::check(&program()).unwrap();
> }
>
> #[test]
> fn the_status_names_the_server() {
>     let run = Fake::new().run(&program(), ["files", "status"]);
>     assert!(run.stdout.contains("https://files.example.com"));
> }
> ```

## Entry points and pages

None.

## Uses

- [module `cli-base::entry`](entry.md) · approximate · 1 relation of a part inside · [`crates/cli-base/src/testkit/check.rs:7`](../../../../crates/cli-base/src/testkit/check.rs#L7)
- [module `cli-base::error`](error.md) · approximate · 1 relation of a part inside · [`crates/cli-base/src/testkit/fake.rs:11`](../../../../crates/cli-base/src/testkit/fake.rs#L11)
- [module `cli-base::machine`](machine.md) · approximate · 1 relation of a part inside · [`crates/cli-base/src/testkit/fake.rs:12`](../../../../crates/cli-base/src/testkit/fake.rs#L12)
- [module `cli-base::program`](program.md) · approximate · 2 relations of parts inside · [`crates/cli-base/src/testkit/check.rs:8`](../../../../crates/cli-base/src/testkit/check.rs#L8)
- [module `cli-base::server`](server.md) · approximate · 1 relation of a part inside · [`crates/cli-base/src/testkit/check.rs:104`](../../../../crates/cli-base/src/testkit/check.rs#L104)

Indirect: 12 more parts, through the parts above.

## Used by

- [crate `agent-cli`](../agent-cli.md) · approximate · 1 relation of a part inside · [`crates/agent-cli/src/testkit.rs:48`](../../../../crates/agent-cli/src/testkit.rs#L48)

## Neighbours

```mermaid
flowchart TB
  crate__agent_cli("crate agent-cli · library"):::outside
  crate__cli_base__entry["module entry"]
  crate__cli_base__error["module error"]
  crate__cli_base__machine["module machine"]
  crate__cli_base__program["module program"]
  crate__cli_base__server["module server"]
  crate__cli_base__testkit["module testkit"]:::this
  crate__agent_cli -.-> crate__cli_base__testkit
  crate__cli_base__testkit -.-> crate__cli_base__entry
  crate__cli_base__testkit -.-> crate__cli_base__error
  crate__cli_base__testkit -.-> crate__cli_base__machine
  crate__cli_base__testkit -.-> crate__cli_base__program
  crate__cli_base__testkit -.-> crate__cli_base__server
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```

## Inside

This part has 2 parts inside, 6 related parts outside and 7 relations.

```mermaid
flowchart TB
  crate__agent_cli("crate agent-cli · library"):::outside
  crate__cli_base__entry["module entry"]:::outside
  crate__cli_base__error["module error"]:::outside
  crate__cli_base__machine["module machine"]:::outside
  crate__cli_base__program["module program"]:::outside
  crate__cli_base__server["module server"]:::outside
  subgraph crate__cli_base__testkit ["module testkit"]
    crate__cli_base__testkit__check["module check"]
    crate__cli_base__testkit__fake["module fake"]
  end
  crate__agent_cli -.-> crate__cli_base__testkit__check
  crate__cli_base__testkit__check -.-> crate__cli_base__entry
  crate__cli_base__testkit__check -.-> crate__cli_base__program
  crate__cli_base__testkit__check -.-> crate__cli_base__server
  crate__cli_base__testkit__fake -.-> crate__cli_base__error
  crate__cli_base__testkit__fake -.-> crate__cli_base__machine
  crate__cli_base__testkit__fake -.-> crate__cli_base__program
  classDef outside stroke-dasharray:4 3
```

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `cli-base::testkit::check`](testkit/check.md) · A check of all commands of a program. · uses 3, used by 1
- [module `cli-base::testkit::fake`](testkit/fake.md) · A computer that is not real: it has only what the test gives it, and it keeps what the program prints. · uses 3, used by 0
