---
type: Part
title: "module cli-base::client"
description: "One HTTP call: a time limit, a size limit, no redirect, and the `success` envelope of the server read."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `cli-base`](../cli-base.md) › module `cli-base::client`

# module `cli-base::client`

- Kind: module
- Code: [`crates/cli-base/src/client.rs`](../../../../crates/cli-base/src/client.rs)

## What it does

> One HTTP call: a time limit, a size limit, no redirect, and the
> `success` envelope of the server read.

## Entry points and pages

None.

## Uses

- [module `cli-base::app`](app.md) · approximate · `use` line · [`crates/cli-base/src/client.rs:13`](../../../../crates/cli-base/src/client.rs#L13)
- [module `cli-base::error`](error.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/client.rs:14`](../../../../crates/cli-base/src/client.rs#L14)
- [module `cli-base::machine`](machine.md) · approximate · `use` line · [`crates/cli-base/src/client.rs:15`](../../../../crates/cli-base/src/client.rs#L15)
- [module `cli-base::output`](output.md) · approximate · `use` line · [`crates/cli-base/src/client.rs:16`](../../../../crates/cli-base/src/client.rs#L16)
- [module `cli-base::token`](token.md) · approximate · `use` line · [`crates/cli-base/src/client.rs:17`](../../../../crates/cli-base/src/client.rs#L17)

Indirect: 2 more parts, through the parts above.

## Used by

- [module `cli-base::builtin`](builtin.md) · approximate · 1 relation of a part inside · [`crates/cli-base/src/builtin/probe.rs:6`](../../../../crates/cli-base/src/builtin/probe.rs#L6)
- [module `cli-base::session`](session.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/session.rs:9`](../../../../crates/cli-base/src/session.rs#L9)

Indirect: 6 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base__app["module app"]
  crate__cli_base__builtin["module builtin"]
  crate__cli_base__client["module client"]:::this
  crate__cli_base__error["module error"]
  crate__cli_base__machine["module machine"]
  crate__cli_base__output["module output"]
  crate__cli_base__session["module session"]
  crate__cli_base__token["module token"]
  crate__cli_base__builtin -.-> crate__cli_base__client
  crate__cli_base__client -.-> crate__cli_base__app
  crate__cli_base__client -.-> crate__cli_base__error
  crate__cli_base__client -.-> crate__cli_base__machine
  crate__cli_base__client -.-> crate__cli_base__output
  crate__cli_base__client -.-> crate__cli_base__token
  crate__cli_base__session -.-> crate__cli_base__client
  classDef this stroke-width:3px
```
