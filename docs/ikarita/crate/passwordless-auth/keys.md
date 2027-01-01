---
type: Part
title: "module passwordless-auth::keys"
description: "Key derivation and keyed digests (RustCrypto `hkdf`, `hmac`, `sha2`)."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `passwordless-auth`](../passwordless-auth.md) › module `passwordless-auth::keys`

# module `passwordless-auth::keys`

- Kind: module
- Code: [`crates/passwordless-auth/src/keys.rs`](../../../../crates/passwordless-auth/src/keys.rs)

## What it does

> Key derivation and keyed digests (RustCrypto `hkdf`, `hmac`, `sha2`).

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `passwordless-auth::evaluate`](evaluate.md) · approximate · `use` line · [`crates/passwordless-auth/src/evaluate.rs:3`](../../../../crates/passwordless-auth/src/evaluate.rs#L3)
- [module `passwordless-auth::issue`](issue.md) · approximate · `use` line · [`crates/passwordless-auth/src/issue.rs:4`](../../../../crates/passwordless-auth/src/issue.rs#L4)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__passwordless_auth__evaluate["module evaluate"]
  crate__passwordless_auth__issue["module issue"]
  crate__passwordless_auth__keys["module keys"]:::this
  crate__passwordless_auth__evaluate -.-> crate__passwordless_auth__keys
  crate__passwordless_auth__issue -.-> crate__passwordless_auth__keys
  classDef this stroke-width:3px
```
