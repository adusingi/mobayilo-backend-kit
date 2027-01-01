---
type: Part
title: "module cli-base::server"
description: "Which server the program calls: the flag, the variable or the default."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `cli-base`](../cli-base.md) › module `cli-base::server`

# module `cli-base::server`

- Kind: module
- Code: [`crates/cli-base/src/server.rs`](../../../../crates/cli-base/src/server.rs)

## What it does

> Which server the program calls: the flag, the variable or the default.

## Entry points and pages

None.

## Uses

- [module `cli-base::app`](app.md) · approximate · `use` line · [`crates/cli-base/src/server.rs:5`](../../../../crates/cli-base/src/server.rs#L5)
- [module `cli-base::error`](error.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/server.rs:6`](../../../../crates/cli-base/src/server.rs#L6)

Indirect: 2 more parts, through the parts above.

## Used by

- [module `cli-base::session`](session.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/session.rs:13`](../../../../crates/cli-base/src/session.rs#L13)
- [module `cli-base::testkit`](testkit.md) · approximate · 1 relation of a part inside · [`crates/cli-base/src/testkit/check.rs:104`](../../../../crates/cli-base/src/testkit/check.rs#L104)

Indirect: 7 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base__app["module app"]
  crate__cli_base__error["module error"]
  crate__cli_base__server["module server"]:::this
  crate__cli_base__session["module session"]
  crate__cli_base__testkit["module testkit"]
  crate__cli_base__server -.-> crate__cli_base__app
  crate__cli_base__server -.-> crate__cli_base__error
  crate__cli_base__session -.-> crate__cli_base__server
  crate__cli_base__testkit -.-> crate__cli_base__server
  classDef this stroke-width:3px
```
