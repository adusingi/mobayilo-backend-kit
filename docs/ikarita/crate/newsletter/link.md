---
type: Part
title: "module newsletter::link"
description: "The links of the newsletter: the confirmation link and the unsubscribe link, how the crate reads them from a query string, and the values of the headers `List-Unsubscribe` and `List-Unsubscribe-Post`."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `newsletter`](../newsletter.md) › module `newsletter::link`

# module `newsletter::link`

- Kind: module
- Code: [`crates/newsletter/src/link.rs`](../../../../crates/newsletter/src/link.rs)

## What it does

> The links of the newsletter: the confirmation link and the unsubscribe
> link, how the crate reads them from a query string, and the values of
> the headers `List-Unsubscribe` and `List-Unsubscribe-Post`.
>
> A link is `<page URL>?t=<token>`. The page (`GET`) and its button
> (`POST`) use the same URL, so the button is
> `<form method="post">` without `action`, and the token never goes into
> a form field. Other query fields (for example tracking fields that a
> mail service adds) are ignored; a second `t` makes the link invalid.
>
> The reader is tolerant of what a mail service or a copy can do to a
> link: it percent-decodes the names and the value, removes white space at
> both ends of the value, and accepts upper-case hexadecimal. The
> signature itself is compared exactly, in constant time.

## Entry points and pages

None.

## Uses

- [module `newsletter::keys`](keys.md) · approximate · `use` line · [`crates/newsletter/src/link.rs:16`](../../../../crates/newsletter/src/link.rs#L16)
- [module `newsletter::sql`](sql.md) · approximate · `use` line · [`crates/newsletter/src/link.rs:18`](../../../../crates/newsletter/src/link.rs#L18)
- [module `newsletter::subscription`](subscription.md) · approximate · `use` line · [`crates/newsletter/src/link.rs:17`](../../../../crates/newsletter/src/link.rs#L17)

Indirect: 1 more part, through the parts above.

## Used by

- [module `newsletter::email`](email.md) · approximate · `use` line · [`crates/newsletter/src/email.rs:8`](../../../../crates/newsletter/src/email.rs#L8)
- [module `newsletter::keys`](keys.md) · approximate · path in the code · [`crates/newsletter/src/keys.rs:108`](../../../../crates/newsletter/src/keys.rs#L108)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__newsletter__email["module email"]
  crate__newsletter__keys["module keys"]
  crate__newsletter__link["module link"]:::this
  crate__newsletter__sql["module sql"]
  crate__newsletter__subscription["module subscription"]
  crate__newsletter__email -.-> crate__newsletter__link
  crate__newsletter__keys -.-> crate__newsletter__link
  crate__newsletter__link -.-> crate__newsletter__keys
  crate__newsletter__link -.-> crate__newsletter__sql
  crate__newsletter__link -.-> crate__newsletter__subscription
  classDef this stroke-width:3px
```
