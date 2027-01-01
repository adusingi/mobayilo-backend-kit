---
type: Part
title: "module cli-base::builtin::probe"
description: "What `login`, `status` and `doctor` find out about the server and the token."
x-ikarita-format: "1"
---

[Map](../../../README.md) › [crate `cli-base`](../../cli-base.md) › [module `cli-base::builtin`](../builtin.md) › module `cli-base::builtin::probe`

# module `cli-base::builtin::probe`

- Kind: module
- Code: [`crates/cli-base/src/builtin/probe.rs`](../../../../../crates/cli-base/src/builtin/probe.rs)

## What it does

> What `login`, `status` and `doctor` find out about the server and the
> token.

## Entry points and pages

None.

## Uses

- [module `cli-base::client`](../client.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/builtin/probe.rs:6`](../../../../../crates/cli-base/src/builtin/probe.rs#L6)
- [module `cli-base::error`](../error.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/builtin/probe.rs:7`](../../../../../crates/cli-base/src/builtin/probe.rs#L7)
- [module `cli-base::plain`](../plain.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/builtin/probe.rs:8`](../../../../../crates/cli-base/src/builtin/probe.rs#L8)
- [module `cli-base::session`](../session.md) · approximate · `use` line · [`crates/cli-base/src/builtin/probe.rs:9`](../../../../../crates/cli-base/src/builtin/probe.rs#L9)
- [module `cli-base::token`](../token.md) · approximate · `use` line · [`crates/cli-base/src/builtin/probe.rs:10`](../../../../../crates/cli-base/src/builtin/probe.rs#L10)

## Used by

- [module `cli-base::builtin::doctor`](doctor.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/builtin/doctor.rs:5`](../../../../../crates/cli-base/src/builtin/doctor.rs#L5)
- [module `cli-base::builtin::login`](login.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/builtin/login.rs:6`](../../../../../crates/cli-base/src/builtin/login.rs#L6)
- [module `cli-base::builtin::status`](status.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/builtin/status.rs:5`](../../../../../crates/cli-base/src/builtin/status.rs#L5)

## Neighbours

```mermaid
flowchart TB
  crate__cli_base__builtin__doctor["module doctor"]
  crate__cli_base__builtin__login["module login"]
  crate__cli_base__builtin__probe["module probe"]:::this
  crate__cli_base__builtin__status["module status"]
  crate__cli_base__client["module client"]:::outside
  crate__cli_base__error["module error"]:::outside
  crate__cli_base__plain["module plain"]:::outside
  crate__cli_base__session["module session"]:::outside
  crate__cli_base__token["module token"]:::outside
  crate__cli_base__builtin__doctor -.-> crate__cli_base__builtin__probe
  crate__cli_base__builtin__login -.-> crate__cli_base__builtin__probe
  crate__cli_base__builtin__probe -.-> crate__cli_base__client
  crate__cli_base__builtin__probe -.-> crate__cli_base__error
  crate__cli_base__builtin__probe -.-> crate__cli_base__plain
  crate__cli_base__builtin__probe -.-> crate__cli_base__session
  crate__cli_base__builtin__probe -.-> crate__cli_base__token
  crate__cli_base__builtin__status -.-> crate__cli_base__builtin__probe
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
