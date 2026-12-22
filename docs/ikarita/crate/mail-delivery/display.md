---
type: Part
title: "module mail-delivery::display"
description: "The one rule for host display text: the sender name and the subject."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `mail-delivery`](../mail-delivery.md) › module `mail-delivery::display`

# module `mail-delivery::display`

- Kind: module
- Code: [`crates/mail-delivery/src/display.rs`](../../../../crates/mail-delivery/src/display.rs)

## What it does

> The one rule for host display text: the sender name and the subject.
>
> The text goes in a JSON field, so `<`, `@` and quotes are allowed. What
> is refused are the characters that break a header line or hide what a
> reader sees: control characters, U+2028 and U+2029, the invisible
> characters (soft hyphen U+00AD, Mongolian vowel separator U+180E,
> zero-width space U+200B, word joiner and invisible operators U+2060 to
> U+2064, byte order mark U+FEFF), the Arabic letter mark U+061C, and the
> bidi embeddings, overrides and isolates (U+202A to U+202E, U+2066 to
> U+2069). Since review 20 (L4) also the characters that show as nothing:
> the Hangul fillers (U+115F, U+1160, U+3164, U+FFA0), the deprecated
> format characters U+206A to U+206F, the interlinear annotations U+FFF9 to
> U+FFFB and the Braille blank U+2800; and the tag characters U+E0000 to
> U+E007F (so the flags of England, Scotland and Wales, which use tags, are
> refused too; other flags are not). The joiners U+200C and U+200D and the
> marks U+200E and U+200F stay: real languages and emoji sequences need them.
>
> The rule is a list, not a look-alike check: a name can still look like
> another one (a Cyrillic letter for a Latin one, another space).
>
> [`is_display_text`] and [`clean_display_text`] give the rule to the host,
> for a text that it shows elsewhere or keeps (for example a product name
> that a user typed and that becomes the sender name).

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `mail-delivery::message`](message.md) · approximate · `use` line · [`crates/mail-delivery/src/message.rs:4`](../../../../crates/mail-delivery/src/message.rs#L4)
- [module `mail-delivery::request`](request.md) · approximate · `use` line · [`crates/mail-delivery/src/request.rs:4`](../../../../crates/mail-delivery/src/request.rs#L4)

Indirect: 2 more parts, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__mail_delivery__display["module display"]:::this
  crate__mail_delivery__message["module message"]
  crate__mail_delivery__request["module request"]
  crate__mail_delivery__message -.-> crate__mail_delivery__display
  crate__mail_delivery__request -.-> crate__mail_delivery__display
  classDef this stroke-width:3px
```
