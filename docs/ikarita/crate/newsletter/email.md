---
type: Part
title: "module newsletter::email"
description: "The confirmation email: subject, text and HTML, in simple English or in the texts of the app."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `newsletter`](../newsletter.md) › module `newsletter::email`

# module `newsletter::email`

- Kind: module
- Code: [`crates/newsletter/src/email.rs`](../../../../crates/newsletter/src/email.rs)

## What it does

> The confirmation email: subject, text and HTML, in simple English or in
> the texts of the app. The rules for the brand and the URLs are the ones
> of `passwordless-email`; the rule for display text is the one of
> `mail-delivery` ([`mail_delivery::is_display_text`]).

## Entry points and pages

None.

## Uses

- [crate `mail-delivery`](../mail-delivery.md) · approximate · path in the code · [`crates/newsletter/src/email.rs:149`](../../../../crates/newsletter/src/email.rs#L149)
- [module `newsletter::link`](link.md) · approximate · `use` line · [`crates/newsletter/src/email.rs:8`](../../../../crates/newsletter/src/email.rs#L8)
- [module `newsletter::sql`](sql.md) · approximate · `use` line · [`crates/newsletter/src/email.rs:9`](../../../../crates/newsletter/src/email.rs#L9)

Indirect: 2 more parts, through the parts above.

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__mail_delivery("crate mail-delivery · library"):::outside
  crate__newsletter__email["module email"]:::this
  crate__newsletter__link["module link"]
  crate__newsletter__sql["module sql"]
  crate__newsletter__email -.-> crate__mail_delivery
  crate__newsletter__email -.-> crate__newsletter__link
  crate__newsletter__email -.-> crate__newsletter__sql
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```

## Inside

This part has 1 part inside, 0 related parts outside and 0 relations.

```mermaid
flowchart TB
  subgraph crate__newsletter__email ["module email"]
    crate__newsletter__email__layout["module layout"]
  end
```

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `newsletter::email::layout`](email/layout.md) · The one look of the confirmation email: text and HTML with the same content, in the style of the sign-in email of `passwordless-email`. · uses 0, used by 0
