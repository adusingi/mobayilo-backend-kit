---
type: Part
title: "module passwordless-auth::random"
description: "Secret generation from the platform random source (`getrandom`)."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `passwordless-auth`](../passwordless-auth.md) › module `passwordless-auth::random`

# module `passwordless-auth::random`

- Kind: module
- Code: [`crates/passwordless-auth/src/random.rs`](../../../../crates/passwordless-auth/src/random.rs)

## What it does

> Secret generation from the platform random source (`getrandom`).
>
> On Cloudflare Workers the source is `crypto.getRandomValues`.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `passwordless-auth::evaluate`](evaluate.md) · approximate · `use` line · [`crates/passwordless-auth/src/evaluate.rs:4`](../../../../crates/passwordless-auth/src/evaluate.rs#L4)
- [module `passwordless-auth::issue`](issue.md) · approximate · `use` line · [`crates/passwordless-auth/src/issue.rs:5`](../../../../crates/passwordless-auth/src/issue.rs#L5)
- [module `passwordless-auth::reservation`](reservation.md) · approximate · `use` line · [`crates/passwordless-auth/src/reservation.rs:5`](../../../../crates/passwordless-auth/src/reservation.rs#L5)
- [module `passwordless-auth::sql`](sql.md) · approximate · 2 relations of parts inside · [`crates/passwordless-auth/src/sql/confirm.rs:7`](../../../../crates/passwordless-auth/src/sql/confirm.rs#L7)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__passwordless_auth__evaluate["module evaluate"]
  crate__passwordless_auth__issue["module issue"]
  crate__passwordless_auth__random["module random"]:::this
  crate__passwordless_auth__reservation["module reservation"]
  crate__passwordless_auth__sql["module sql"]
  crate__passwordless_auth__evaluate -.-> crate__passwordless_auth__random
  crate__passwordless_auth__issue -.-> crate__passwordless_auth__random
  crate__passwordless_auth__reservation -.-> crate__passwordless_auth__random
  crate__passwordless_auth__sql -.-> crate__passwordless_auth__random
  classDef this stroke-width:3px
```
