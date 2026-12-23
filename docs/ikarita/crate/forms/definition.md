---
type: Part
title: "module forms::definition"
description: "The one definition of a form: a `const` list of fields."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `forms`](../forms.md) › module `forms::definition`

# module `forms::definition`

- Kind: module
- Code: [`crates/forms/src/definition.rs`](../../../../crates/forms/src/definition.rs)

## What it does

> The one definition of a form: a `const` list of fields. The same
> definition checks a `POST` ([`crate::Form::receive`]) and writes the HTML
> ([`crate::Form::html`]), so the two cannot disagree.

## Entry points and pages

None.

## Uses

None.

## Used by

- [module `forms::entry`](entry.md) · approximate · `use` line, path in the code · [`crates/forms/src/entry.rs:6`](../../../../crates/forms/src/entry.rs#L6)
- [module `forms::form`](form.md) · approximate · `use` line, path in the code · [`crates/forms/src/form.rs:5`](../../../../crates/forms/src/form.rs#L5)
- [module `forms::html`](html.md) · approximate · `use` line, path in the code · [`crates/forms/src/html.rs:6`](../../../../crates/forms/src/html.rs#L6)
- [module `forms::read`](read.md) · approximate · `use` line, path in the code · [`crates/forms/src/read.rs:3`](../../../../crates/forms/src/read.rs#L3)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__forms__definition["module definition"]:::this
  crate__forms__entry["module entry"]
  crate__forms__form["module form"]
  crate__forms__html["module html"]
  crate__forms__read["module read"]
  crate__forms__entry -.-> crate__forms__definition
  crate__forms__form -.-> crate__forms__definition
  crate__forms__html -.-> crate__forms__definition
  crate__forms__read -.-> crate__forms__definition
  classDef this stroke-width:3px
```
