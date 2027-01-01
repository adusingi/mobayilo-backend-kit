---
type: Part
title: "crate newsletter"
description: "A newsletter list for D1 and SQLite: subscribe with a confirmation email (double opt-in), a guarded SQL contract with send limits, and unsubscribe links for a person and for the one-click POST of a mail client (RFC 8058)."
x-ikarita-format: "1"
---

[Map](../README.md) › crate `newsletter`

# crate `newsletter`

- Kind: crate
- Output: library
- Code: [`crates/newsletter/src/lib.rs`](../../../crates/newsletter/src/lib.rs)

## What it does

The `description` in `Cargo.toml`: A newsletter list for D1 and SQLite: subscribe with a confirmation email (double opt-in), a guarded SQL contract with send limits, and unsubscribe links for a person and for the one-click POST of a mail client (RFC 8058).

The doc comment:

> A newsletter list: people subscribe, confirm by email (double opt-in),
> and unsubscribe with a link that works for a person and for the
> one-click `POST` of a mail client (RFC 8058).
>
> The crate is pure: no I/O, no database and no clock. The app passes the
> time, runs the SQL of [`sql`] with its own driver (D1 on a Worker, SQLx
> on SQLite), reads the form with `forms`, limits requests with
> `rate-limit`, and sends the confirmation email with `mail-delivery`. The
> crate does **not** send the newsletter.
>
> The steps:
>
> 1. [`Subscription::new`] checks the address (its inbox,
>    [`Subscription::mailbox`], is the key of the row), a name and the
>    source; [`sql::subscribe`] makes a new confirmation token and ONE
>    guarded statement; [`sql::Subscribe::decide`] gives the token only
>    when the statement stored it. Show [`SUBSCRIBE_ANSWER`] in every case
>    but a storage failure, and send the email after the answer.
> 2. [`confirmation_email`] writes the email with the link to the confirm
>    page. The page (`GET`) reads [`sql::confirm_page`] and changes
>    nothing; it shows the name in a field and the consent sentence. Its
>    button (`POST`) runs [`sql::confirm`], a batch of two statements,
>    with the name and the consent version of that `POST` ([`Consent`]).
> 3. [`NewsletterKeys::unsubscribe_url`] and [`unsubscribe_headers`] give
>    the link of each newsletter email. [`UnsubscribeLink::read`] checks
>    it; only a `POST` gets the batch of [`sql::unsubscribe`].
> 4. [`sql`] also reads the confirmed subscribers in pages, counts them by
>    state, forgets one inbox, and prunes old pending rows.
>
> Keys, tokens, requests and statements have no `Debug` that shows them:
>
> ```compile_fail,E0277
> let keys = newsletter::NewsletterKeys::new(&[7; 32]).unwrap();
> println!("{:?}", keys);
> ```
>
> ```compile_fail,E0277
> let s = newsletter::Subscription::new("news", "ana@example.com", None, "footer").unwrap();
> println!("{:?}", s);
> ```
>
> ```compile_fail,E0277
> let statement = newsletter::sql::prune(1_766_000_000).unwrap();
> println!("{:?}", statement.params()[0]);
> ```
>
> ```compile_fail,E0277
> let keys = newsletter::NewsletterKeys::new(&[7; 32]).unwrap();
> let s = newsletter::Subscription::new("news", "ana@example.com", None, "footer").unwrap();
> let decision = newsletter::sql::subscribe(&keys, &s, 1_766_000_000).unwrap().decide(Ok(1));
> println!("{:?}", decision);
> ```
>
> ```compile_fail,E0277
> let keys = newsletter::NewsletterKeys::new(&[7; 32]).unwrap();
> let url = keys.unsubscribe_url("news", 1, "https://example.com/u").unwrap();
> let link = newsletter::UnsubscribeLink::read(&keys, "news", &url[22..]).unwrap();
> println!("{:?}", link);
> ```
>
> ```compile_fail,E0277
> let headers = newsletter::unsubscribe_headers("https://example.com/u?t=1.00").unwrap();
> println!("{:?}", headers);
> ```
>
> ```compile_fail,E0277
> let link = newsletter::ConfirmLink::read("t=00").unwrap();
> println!("{:?}", link);
> ```
>
> Modules: `keys` derives the keys and makes the tokens, `subscription`
> checks the input of a subscribe, `link` reads and writes the links and
> the headers, `email` writes the confirmation email, [`sql`] holds the
> storage contract.

## Entry points and pages

None.

## Uses

- [crate `mail-delivery`](mail-delivery.md) · exact · Cargo dependency, and 2 relations of parts inside · [`crates/newsletter/Cargo.toml:17`](../../../crates/newsletter/Cargo.toml#L17)

Indirect: 1 more part, through the parts above.

## Used by

- [crate `worker-host`](worker-host.md) · exact · Cargo dependency, and 1 relation of a part inside · [`crates/worker-host/Cargo.toml:23`](../../../crates/worker-host/Cargo.toml#L23)

## Neighbours

```mermaid
flowchart TB
  crate__mail_delivery("crate mail-delivery · library")
  crate__newsletter("crate newsletter · library"):::this
  crate__worker_host("crate worker-host · library")
  crate__newsletter --> crate__mail_delivery
  crate__worker_host --> crate__newsletter
  classDef this stroke-width:3px
```

## Inside

This part has 5 parts inside, 2 related parts outside and 11 relations.

```mermaid
flowchart TB
  crate__mail_delivery("crate mail-delivery · library"):::outside
  crate__worker_host("crate worker-host · library"):::outside
  subgraph crate__newsletter ["crate newsletter · library"]
    crate__newsletter__email["module email"]
    crate__newsletter__keys["module keys"]
    crate__newsletter__link["module link"]
    crate__newsletter__sql["module sql"]
    crate__newsletter__subscription["module subscription"]
  end
  crate__worker_host -.-> crate__newsletter__sql
  crate__newsletter__email -.-> crate__mail_delivery
  crate__newsletter__email -.-> crate__newsletter__link
  crate__newsletter__email -.-> crate__newsletter__sql
  crate__newsletter__keys -.-> crate__newsletter__link
  crate__newsletter__link -.-> crate__newsletter__keys
  crate__newsletter__link -.-> crate__newsletter__sql
  crate__newsletter__link -.-> crate__newsletter__subscription
  crate__newsletter__sql -.-> crate__newsletter__keys
  crate__newsletter__sql -.-> crate__newsletter__subscription
  crate__newsletter__subscription -.-> crate__mail_delivery
  classDef outside stroke-dasharray:4 3
```

The rows are the rows of the interactive page. A part is above the parts that it uses, or in the same row, except in a cycle.

### Row 1

- [module `newsletter::email`](newsletter/email.md) · The confirmation email: subject, text and HTML, in simple English or in the texts of the app. · uses 3, used by 0

### Row 2

- [module `newsletter::link`](newsletter/link.md) · The links of the newsletter: the confirmation link and the unsubscribe link, how the crate reads them from a query string, and the values of the headers `List-Unsubscribe` and `List-Unsubscribe-Post`. · uses 3, used by 2

### Row 3

- [module `newsletter::keys`](newsletter/keys.md) · The keys of the crate, derived from the app's 32-byte master key with HKDF-SHA256 (RustCrypto `hkdf`, `hmac`, `sha2`), the confirmation token, its keyed digest, and the signature of an unsubscribe link. · uses 1, used by 2
- [module `newsletter::sql`](newsletter/sql.md) · The storage contract for Cloudflare D1 and SQLite. · uses 2, used by 3
- [module `newsletter::subscription`](newsletter/subscription.md) · The checked input of one subscribe (the list, the address, a name and the source) and of one confirm (the name and the consent version that the person who has the inbox chose). · uses 1, used by 2
