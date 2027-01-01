---
type: Part
title: "module newsletter::keys"
description: "The keys of the crate, derived from the app's 32-byte master key with HKDF-SHA256 (RustCrypto `hkdf`, `hmac`, `sha2`), the confirmation token, its keyed digest, and the signature of an unsubscribe link."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `newsletter`](../newsletter.md) › module `newsletter::keys`

# module `newsletter::keys`

- Kind: module
- Code: [`crates/newsletter/src/keys.rs`](../../../../crates/newsletter/src/keys.rs)

## What it does

> The keys of the crate, derived from the app's 32-byte master key with
> HKDF-SHA256 (RustCrypto `hkdf`, `hmac`, `sha2`), the confirmation token,
> its keyed digest, and the signature of an unsubscribe link.

## Entry points and pages

None.

## Uses

- [module `newsletter::link`](link.md) · approximate · path in the code · [`crates/newsletter/src/keys.rs:108`](../../../../crates/newsletter/src/keys.rs#L108)

Indirect: 3 more parts, through the parts above.

## Used by

- [module `newsletter::link`](link.md) · approximate · `use` line · [`crates/newsletter/src/link.rs:16`](../../../../crates/newsletter/src/link.rs#L16)
- [module `newsletter::sql`](sql.md) · approximate · 1 relation of a part inside · [`crates/newsletter/src/sql/subscribe.rs:4`](../../../../crates/newsletter/src/sql/subscribe.rs#L4)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__newsletter__keys["module keys"]:::this
  crate__newsletter__link["module link"]
  crate__newsletter__sql["module sql"]
  crate__newsletter__keys -.-> crate__newsletter__link
  crate__newsletter__link -.-> crate__newsletter__keys
  crate__newsletter__sql -.-> crate__newsletter__keys
  classDef this stroke-width:3px
```
