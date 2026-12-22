---
type: Part
title: "module forms::turnstile"
description: "Cloudflare Turnstile, optional and off by default: the Siteverify request and the reading of its answer."
x-ikarita-format: "1"
---

[Map](../../README.md) › [crate `forms`](../forms.md) › module `forms::turnstile`

# module `forms::turnstile`

- Kind: module
- Code: [`crates/forms/src/turnstile.rs`](../../../../crates/forms/src/turnstile.rs)

## What it does

> Cloudflare Turnstile, optional and off by default: the Siteverify
> request and the reading of its answer. The crate sends nothing; the app
> sends the request with its own `fetch` and passes the answer back.
>
> Facts from Cloudflare's documentation ("Validate the token"): the
> endpoint is `POST https://challenges.cloudflare.com/turnstile/v0/siteverify`;
> the body can be `application/x-www-form-urlencoded` with `secret`,
> `response` and the optional `remoteip`; the answer is JSON with
> `success`, `hostname`, `action` and `error-codes`; a token has at most
> 2 048 characters, is valid for 300 seconds and is meant for one use.

## Entry points and pages

None.

## Uses

- [bot check service `Cloudflare Turnstile`](../../outside-service/service-cloudflare-turnstile.md) · approximate · address `challenges.cloudflare.com` · [`crates/forms/src/turnstile.rs:15`](../../../../crates/forms/src/turnstile.rs#L15)

## Used by

None.

## Neighbours

```mermaid
flowchart TB
  crate__forms__turnstile["module turnstile"]:::this
  outside_service__service_cloudflare_turnstile[/"bot check service Cloudflare Turnstile"/]:::outside
  crate__forms__turnstile -.-> outside_service__service_cloudflare_turnstile
  classDef this stroke-width:3px
  classDef outside stroke-dasharray:4 3
```
