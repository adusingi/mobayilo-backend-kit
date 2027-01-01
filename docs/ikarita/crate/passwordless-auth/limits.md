---
type: Part
title: "module passwordless-auth::limits"
description: "The fail-closed policy for sign-in emails: per address and client, per client, per network, and per address and principal, per hour and per day, and the ration of emails that carry a code (review 10, finding M1)."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `passwordless-auth`](../passwordless-auth.md) › module `passwordless-auth::limits`

# module `passwordless-auth::limits`

- Kind: module
- Code: [`crates/passwordless-auth/src/limits.rs`](../../../../crates/passwordless-auth/src/limits.rs)

## What it does

> The fail-closed policy for sign-in emails: per address and client, per
> client, per network, and per address and principal, per hour and per
> day, and the ration of emails that carry a code (review 10, finding M1).

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `passwordless-auth::sql`](sql.md) · approximate · 1 relation of a part inside · [`crates/passwordless-auth/src/sql/sends.rs:4`](../../../../crates/passwordless-auth/src/sql/sends.rs#L4)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__passwordless_auth__limits["module limits"]:::this
  crate__passwordless_auth__sql["module sql"]
  crate__passwordless_auth__sql -.-> crate__passwordless_auth__limits
  classDef this stroke-width:3px
```
