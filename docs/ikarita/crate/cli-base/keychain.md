---
type: Part
title: "module cli-base::keychain"
description: "The keychain of the operating system: macOS Keychain, Windows Credential Manager, and the Secret Service on Linux."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `cli-base`](../cli-base.md) › module `cli-base::keychain`

# module `cli-base::keychain`

- Kind: module
- Code: [`crates/cli-base/src/keychain.rs`](../../../../crates/cli-base/src/keychain.rs)

## What it does

> The keychain of the operating system: macOS Keychain, Windows Credential
> Manager, and the Secret Service on Linux.

## Entry points and pages

None.

## Uses

- [module `cli-base::error`](error.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/keychain.rs:6`](../../../../crates/cli-base/src/keychain.rs#L6)
- [module `cli-base::machine`](machine.md) · approximate · `use` line · [`crates/cli-base/src/keychain.rs:7`](../../../../crates/cli-base/src/keychain.rs#L7)

Indirect: 2 more parts, through the parts above.

## Used by

- [module `cli-base::machine`](machine.md) · approximate · `use` line, path in the code · [`crates/cli-base/src/machine.rs:9`](../../../../crates/cli-base/src/machine.rs#L9)

Indirect: 12 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__cli_base__error["module error"]
  crate__cli_base__keychain["module keychain"]:::this
  crate__cli_base__machine["module machine"]
  crate__cli_base__keychain -.-> crate__cli_base__error
  crate__cli_base__keychain -.-> crate__cli_base__machine
  crate__cli_base__machine -.-> crate__cli_base__keychain
  classDef this stroke-width:3px
```
