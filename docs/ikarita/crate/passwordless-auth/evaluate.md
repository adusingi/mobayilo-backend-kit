---
type: Part
title: "module passwordless-auth::evaluate"
description: "Pure proof comparison on a reserved attempt."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `passwordless-auth`](../passwordless-auth.md) › module `passwordless-auth::evaluate`

# module `passwordless-auth::evaluate`

- Kind: module
- Code: [`crates/passwordless-auth/src/evaluate.rs`](../../../../crates/passwordless-auth/src/evaluate.rs)

## What it does

> Pure proof comparison on a reserved attempt.

## Entry points and pages

None.

## Uses

- [module `passwordless-auth::keys`](keys.md) · approximate · `use` line · [`crates/passwordless-auth/src/evaluate.rs:3`](../../../../crates/passwordless-auth/src/evaluate.rs#L3)
- [module `passwordless-auth::random`](random.md) · approximate · `use` line · [`crates/passwordless-auth/src/evaluate.rs:4`](../../../../crates/passwordless-auth/src/evaluate.rs#L4)
- [module `passwordless-auth::reservation`](reservation.md) · approximate · `use` line, path in the code · [`crates/passwordless-auth/src/evaluate.rs:5`](../../../../crates/passwordless-auth/src/evaluate.rs#L5)

Indirect: 1 more part, through the parts above.

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__passwordless_auth__evaluate["module evaluate"]:::this
  crate__passwordless_auth__keys["module keys"]
  crate__passwordless_auth__random["module random"]
  crate__passwordless_auth__reservation["module reservation"]
  crate__passwordless_auth__evaluate -.-> crate__passwordless_auth__keys
  crate__passwordless_auth__evaluate -.-> crate__passwordless_auth__random
  crate__passwordless_auth__evaluate -.-> crate__passwordless_auth__reservation
  classDef this stroke-width:3px
```
