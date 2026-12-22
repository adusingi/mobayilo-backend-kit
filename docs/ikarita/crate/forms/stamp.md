---
type: Part
title: "module forms::stamp"
description: "The signed stamp: a hidden value with the time when the page was made, a random number, and an HMAC-SHA256 bound to the form name."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `forms`](../forms.md) › module `forms::stamp`

# module `forms::stamp`

- Kind: module
- Code: [`crates/forms/src/stamp.rs`](../../../../crates/forms/src/stamp.rs)

## What it does

> The signed stamp: a hidden value with the time when the page was made,
> a random number, and an HMAC-SHA256 bound to the form name.
>
> Text: `1.<issued_at>.<nonce>.<mac>`, with `issued_at` in Unix seconds,
> `nonce` 16 random bytes and `mac` 32 bytes, both in lowercase
> hexadecimal: at most 111 bytes. The MAC covers the form name, the time
> and the nonce, so a changed stamp, or the stamp of another form, does
> not verify. The digest of the nonce makes one send per stamp
> ([`crate::sql::RECORD_SEND`]).

## Entry points and pages

None.

## Uses

- [module `forms::hex`](hex.md) · approximate · `use` line, path in the code · [`crates/forms/src/stamp.rs:12`](../../../../crates/forms/src/stamp.rs#L12)
- [module `forms::keys`](keys.md) · approximate · `use` line, path in the code · [`crates/forms/src/stamp.rs:11`](../../../../crates/forms/src/stamp.rs#L11)

## Used by

- [module `forms::receive`](receive.md) · approximate · `use` line, path in the code · [`crates/forms/src/receive.rs:6`](../../../../crates/forms/src/receive.rs#L6)

## Neighbours

```mermaid
flowchart TB
  crate__forms__hex["module hex"]
  crate__forms__keys["module keys"]
  crate__forms__receive["module receive"]
  crate__forms__stamp["module stamp"]:::this
  crate__forms__receive -.-> crate__forms__stamp
  crate__forms__stamp -.-> crate__forms__hex
  crate__forms__stamp -.-> crate__forms__keys
  classDef this stroke-width:3px
```
