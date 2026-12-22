---
type: Part
title: "crate passwordless-email"
description: "Bounded rendering of the passwordless sign-in email (subject, text, HTML), with no I/O."
x-ikarita-format: "1"
---

[Map](../README.md) › crate `passwordless-email`

# crate `passwordless-email`

- Kind: crate
- Output: library
- Code: [`crates/passwordless-email/src/lib.rs`](../../../crates/passwordless-email/src/lib.rs)

## What it does

The `description` in `Cargo.toml`: Bounded rendering of the passwordless sign-in email (subject, text, HTML), with no I/O.

The doc comment:

> Pure, bounded passwordless email rendering. No account policy or I/O.
>
> The caller owns the trusted application origin, challenge issuance, expiry
> and atomic consumption. Rendering neither creates nor verifies credentials,
> and the crate has no framework, database, async runtime, filesystem, SMTP,
> cryptography or network dependency; `url` is its only dependency.
>
> Storage boundary (not implemented here): a host application stores only
> digests of the code and link, and must consume a challenge with a single
> atomic conditional write that both checks "unclaimed, unexpired, attempts
> remaining" and marks it claimed, then rotates the session. PostgreSQL may
> use a row lock; native SQLite and Cloudflare D1 can use one
> `UPDATE ... WHERE claimed IS NULL AND expires > ? RETURNING ...` statement
> (or a D1 batch) without an interactive SQL transaction.

## Entry points and pages

None.

## Uses

None.

## Used by

None.

## Neighbours

None.

## Inside

This part has 2 parts inside, 0 related parts outside and 1 relation.

```mermaid
flowchart TB
  subgraph crate__passwordless_email ["crate passwordless-email · library"]
    crate__passwordless_email__check["module check"]
    crate__passwordless_email__layout["module layout"]
  end
  crate__passwordless_email__layout -.-> crate__passwordless_email__check
```

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `passwordless-email::layout`](passwordless-email/layout.md) · The one look of the sign-in email: text and HTML with the same content. · uses 1, used by 0

### Row 2

- [module `passwordless-email::check`](passwordless-email/check.md) · Input checks and HTML escaping that both renderers share. · uses 0, used by 1
