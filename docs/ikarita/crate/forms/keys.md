---
type: Part
title: "module forms::keys"
description: "The keys of the crate, derived from the app's 32-byte master key with HKDF-SHA256 (RustCrypto `hkdf`, `hmac`, `sha2`), and the keyed digests that the table of the daily limits stores."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `forms`](../forms.md) › module `forms::keys`

# module `forms::keys`

- Kind: module
- Code: [`crates/forms/src/keys.rs`](../../../../crates/forms/src/keys.rs)

## What it does

> The keys of the crate, derived from the app's 32-byte master key with
> HKDF-SHA256 (RustCrypto `hkdf`, `hmac`, `sha2`), and the keyed digests
> that the table of the daily limits stores.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `forms::stamp`](stamp.md) · approximate · `use` line, path in the code · [`crates/forms/src/stamp.rs:11`](../../../../crates/forms/src/stamp.rs#L11)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__forms__keys["module keys"]:::this
  crate__forms__stamp["module stamp"]
  crate__forms__stamp -.-> crate__forms__keys
  classDef this stroke-width:3px
```
