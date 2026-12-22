---
type: Part
title: "module forms::html"
description: "The form as HTML: accessible, without JavaScript, without CSS and without inline style, so a strict content security policy works."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `forms`](../forms.md) › module `forms::html`

# module `forms::html`

- Kind: module
- Code: [`crates/forms/src/html.rs`](../../../../crates/forms/src/html.rs)

## What it does

> The form as HTML: accessible, without JavaScript, without CSS and
> without inline style, so a strict content security policy works. Every
> value is escaped. The ids are `<form>-<field>`, with `-hint` and
> `-error` for the texts that `aria-describedby` names.

## Entry points and pages

None.

## Uses

- [module `forms::definition`](definition.md) · approximate · `use` line, path in the code · [`crates/forms/src/html.rs:6`](../../../../crates/forms/src/html.rs#L6)
- [module `forms::entry`](entry.md) · approximate · `use` line · [`crates/forms/src/html.rs:7`](../../../../crates/forms/src/html.rs#L7)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__forms__definition["module definition"]
  crate__forms__entry["module entry"]
  crate__forms__html["module html"]:::this
  crate__forms__html -.-> crate__forms__definition
  crate__forms__html -.-> crate__forms__entry
  classDef this stroke-width:3px
```
