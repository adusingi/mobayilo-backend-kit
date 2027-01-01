---
type: Part
title: "module passwordless-auth::issue"
description: "Challenge issuance: random code, link token, identifier and the pending session of the asking browser."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `passwordless-auth`](../passwordless-auth.md) › module `passwordless-auth::issue`

# module `passwordless-auth::issue`

- Kind: module
- Code: [`crates/passwordless-auth/src/issue.rs`](../../../../crates/passwordless-auth/src/issue.rs)

## What it does

> Challenge issuance: random code, link token, identifier and the pending
> session of the asking browser.

## Entry points and pages

None.

## Uses

- [module `passwordless-auth::keys`](keys.md) · approximate · `use` line · [`crates/passwordless-auth/src/issue.rs:4`](../../../../crates/passwordless-auth/src/issue.rs#L4)
- [module `passwordless-auth::random`](random.md) · approximate · `use` line · [`crates/passwordless-auth/src/issue.rs:5`](../../../../crates/passwordless-auth/src/issue.rs#L5)

## Used by

- [module `passwordless-auth::reservation`](reservation.md) · approximate · `use` line · [`crates/passwordless-auth/src/reservation.rs:4`](../../../../crates/passwordless-auth/src/reservation.rs#L4)
- [module `passwordless-auth::sql`](sql.md) · approximate · 3 relations of parts inside · [`crates/passwordless-auth/src/sql/confirm.rs:112`](../../../../crates/passwordless-auth/src/sql/confirm.rs#L112)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__passwordless_auth__issue["module issue"]:::this
  crate__passwordless_auth__keys["module keys"]
  crate__passwordless_auth__random["module random"]
  crate__passwordless_auth__reservation["module reservation"]
  crate__passwordless_auth__sql["module sql"]
  crate__passwordless_auth__issue -.-> crate__passwordless_auth__keys
  crate__passwordless_auth__issue -.-> crate__passwordless_auth__random
  crate__passwordless_auth__reservation -.-> crate__passwordless_auth__issue
  crate__passwordless_auth__sql -.-> crate__passwordless_auth__issue
  classDef this stroke-width:3px
```
