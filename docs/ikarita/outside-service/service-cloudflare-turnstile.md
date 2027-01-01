---
type: Part
title: "bot check service Cloudflare Turnstile"
description: "Bot check service."
x-ikarita-format: "1"
---

[Map](../README.md) › bot check service `Cloudflare Turnstile`

# bot check service `Cloudflare Turnstile`

- Kind: bot check service
- Role: outside service
- Code: [`crates/forms/src/turnstile.rs:15`](../../../crates/forms/src/turnstile.rs#L15)

## Used for

`forms ›`

- [module `forms::turnstile`](../crate/forms/turnstile.md): Cloudflare Turnstile, optional and off by default: the Siteverify request and the reading of its answer. Address `challenges.cloudflare.com`.

## What it does

- Host: `challenges.cloudflare.com`

## Not known from the code

- Whether a key of this service is set in production. The map reads the names of variables, never their values.
- Why the app needs this service, beyond what the descriptions of its users say.
- What the app does when this service fails or has no key, and which other service can do the same job.
- How important this service is for the people who use the app.
- Whether the code calls this address in production. The map found the address as a text in the code.

## Uses

None.

## Used by

- [crate `forms`](../crate/forms.md) · approximate · 1 relation of a part inside · [`crates/forms/src/turnstile.rs:15`](../../../crates/forms/src/turnstile.rs#L15)

Indirect: 1 more part, through the parts above.

## Neighbours

```mermaid
flowchart TB
  crate__forms("crate forms · library")
  outside_service__service_cloudflare_turnstile[/"bot check service Cloudflare Turnstile"/]:::this
  crate__forms -.-> outside_service__service_cloudflare_turnstile
  classDef this stroke-width:3px
```
