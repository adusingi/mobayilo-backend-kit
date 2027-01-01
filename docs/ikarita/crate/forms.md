---
type: Part
title: "crate forms"
description: "Public forms with spam protection: fields checked by one definition, accessible HTML without JavaScript, a signed stamp, a trap field, a link limit, one guarded SQL statement for one send per stamp and the daily limits, and an optional Turnstile check."
x-ikarita-format: "1"
---

[Map](../README.md) › crate `forms`

# crate `forms`

- Kind: crate
- Output: library
- Code: [`crates/forms/src/lib.rs`](../../../crates/forms/src/lib.rs)

## What it does

The `description` in `Cargo.toml`: Public forms with spam protection: fields checked by one definition, accessible HTML without JavaScript, a signed stamp, a trap field, a link limit, one guarded SQL statement for one send per stamp and the daily limits, and an optional Turnstile check.

The doc comment:

> Public forms with spam protection: contact and feedback forms whose
> fields are checked by one definition, written as accessible HTML that
> needs no JavaScript, and guarded by layers that need no account at
> another service.
>
> The crate is pure: no I/O, no database and no clock. The app passes the
> time, runs the SQL of [`sql`] with its own driver, sends the email with
> `mail-delivery`, and counts the minute limits with `rate-limit`.
>
> The layers of one `POST`, in order:
>
> 1. [`check_request`]: the same origin, and the declared size.
> 2. [`Form::receive`]: the size, a field that comes twice, the trap
>    field, the signed stamp (signature, form, age), the fields with their
>    link limits. The answer is [`Accepted`] or a typed [`Refusal`].
> 3. Optional: Cloudflare Turnstile ([`turnstile`]).
> 4. [`sql::record`]: one send per stamp and the daily limits, in one
>    batch of two statements; [`sql::Record::decide`] gives the
>    [`sql::SendDecision`].
>
> Values, stamps, keys and statements have no `Debug` that shows them:
>
> ```compile_fail,E0277
> let keys = forms::FormKeys::new(&[7; 32]).unwrap();
> println!("{:?}", keys);
> ```
>
> ```compile_fail,E0277
> const F: forms::Form = forms::Form::new("f", &[forms::Field::line("a", "A")]);
> let keys = forms::FormKeys::new(&[7; 32]).unwrap();
> let stamp = keys.stamp(&F, 1_766_000_000).unwrap();
> println!("{:?}", stamp);
> ```
>
> ```compile_fail,E0277
> let statement = forms::sql::prune(1_766_000_000).unwrap();
> println!("{:?}", statement.params()[0]);
> ```
>
> Modules: `definition` and `form` hold the definition and its `const`
> checks, `read` reads a body and checks each field, `entry` holds the
> typed and checked values, `stamp` and `keys` the signed stamp and the
> keyed digests, `origin` the checks before the body, `receive` the order
> of the layers, `html` the HTML, [`turnstile`] the optional Turnstile
> check, [`sql`] the storage contract.

## Entry points and pages

None.

## Uses

- [crate `mail-delivery`](mail-delivery.md) · exact · Cargo dependency, and 1 relation of a part inside · [`crates/forms/Cargo.toml:18`](../../../crates/forms/Cargo.toml#L18)
- [bot check service `Cloudflare Turnstile`](../outside-service/service-cloudflare-turnstile.md) · approximate · 1 relation of a part inside · [`crates/forms/src/turnstile.rs:15`](../../../crates/forms/src/turnstile.rs#L15)

Indirect: 1 more part, through the parts above.

## Used by

- [crate `worker-host`](worker-host.md) · exact · Cargo dependency, and 1 relation of a part inside · [`crates/worker-host/Cargo.toml:19`](../../../crates/worker-host/Cargo.toml#L19)

## Neighbours

```mermaid
flowchart TB
  crate__forms("crate forms · library"):::this
  crate__mail_delivery("crate mail-delivery · library")
  crate__worker_host("crate worker-host · library")
  outside_service__service_cloudflare_turnstile[/"bot check service Cloudflare Turnstile"/]
  crate__forms --> crate__mail_delivery
  crate__forms -.-> outside_service__service_cloudflare_turnstile
  crate__worker_host --> crate__forms
  classDef this stroke-width:3px
```

## Inside

This part has 12 parts inside, 3 related parts outside and 14 relations.

The picture is too large for this page. Run `ikarita open` to see it in the interactive page.

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `forms::form`](forms/form.md) · `Form`: a name and its fields, checked by `const` code, so that a wrong definition stops the build when the form is a `const`. · uses 1, used by 0
- [module `forms::html`](forms/html.md) · The form as HTML: accessible, without JavaScript, without CSS and without inline style, so a strict content security policy works. · uses 2, used by 0
- [module `forms::origin`](forms/origin.md) · The checks of the request before its body is read: the same-origin rule and the declared size. · uses 0, used by 0
- [module `forms::receive`](forms/receive.md) · The layers of one `POST` in their order, and the typed answer: `Accepted` or a `Refusal`. · uses 3, used by 0
- [module `forms::sql`](forms/sql.md) · The storage contract for Cloudflare D1 and SQLite: one send per stamp and the daily limits. · uses 0, used by 1
- [module `forms::turnstile`](forms/turnstile.md) · Cloudflare Turnstile, optional and off by default: the Siteverify request and the reading of its answer. · uses 1, used by 0

### Row 2

- [module `forms::read`](forms/read.md) · Reading a urlencoded `POST` body, and the checks of each field. · uses 3, used by 1

### Row 3

- [module `forms::definition`](forms/definition.md) · The one definition of a form: a `const` list of fields. · uses 0, used by 4
- [module `forms::entry`](forms/entry.md) · What a person typed (`Entry`), what is wrong with it (`Problem`), and the checked values (`Checked`). · uses 1, used by 3
- [module `forms::hex`](forms/hex.md) · Lowercase hexadecimal for the stamp. · uses 0, used by 1
- [module `forms::keys`](forms/keys.md) · The keys of the crate, derived from the app's 32-byte master key with HKDF-SHA256 (RustCrypto `hkdf`, `hmac`, `sha2`), and the keyed digests that the table of the daily limits stores. · uses 0, used by 1
- [module `forms::stamp`](forms/stamp.md) · The signed stamp: a hidden value with the time when the page was made, a random number, and an HMAC-SHA256 bound to the form name. · uses 2, used by 1
