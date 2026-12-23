---
type: Guide
title: newsletter
description: A newsletter list for Rust and Cloudflare Workers — people subscribe, confirm by email (double opt-in) and unsubscribe with a link that also works for the one-click button of a mail client (RFC 8058); a guarded SQL contract for D1 and SQLite with send limits. It does not send the newsletter.
tags: [rust, newsletter, double-opt-in, unsubscribe, cloudflare-workers, d1, sqlite]
---

# newsletter

Maintained by adusingi. AI tools wrote much of the code.

A newsletter list: people subscribe, confirm by email, and unsubscribe.

A visitor types an email address in a form. The app sends one email with a link. Only
when the person opens the link and presses "Confirm" is the address on the list
("double opt-in"). Every newsletter email then has a link to unsubscribe. That link
works without a password, for as long as the email exists, and the "Unsubscribe" button
that Gmail and other mail apps show uses it too.

The crate is pure: no I/O, no database and no clock. Your app runs the SQL with its own
driver (D1 on a Worker, SQLx on SQLite), reads the form with `forms`, limits requests
with `rate-limit`, and sends the confirmation email with `mail-delivery`. It builds for
`wasm32-unknown-unknown` (Cloudflare Workers) with no feature flag and no C compiler.

## The crate does not send the newsletter

It keeps the list and sends nothing. **Do not send the newsletter with ZeptoMail.** Its
terms forbid it: "You agree not to use the Email Channel for sending mass emailing
campaigns, including but not limited to marketing emails, promotional emails and
newsletters" (www.zoho.com/zeptomail/terms.html, read on 2026-12-23). Use a service
that permits newsletters, and give it the confirmed addresses and the unsubscribe link
of each person.

The confirmation email is one message that one person asked for. The terms of ZeptoMail
do not name this kind of email, so ask Zoho before you send it with ZeptoMail.

## What it guarantees

- **One answer for every visitor.** After a subscribe, show the same text in every case
  (`newsletter::SUBSCRIBE_ANSWER`):

  > If this address is not on the list yet, we sent a link to confirm it.

  A new address, a pending one, an unsubscribed one, a confirmed one and a refused
  repeat all get this text. A different text ("you are already subscribed") tells a
  stranger who is on your list. Only a storage failure has its own text, and that
  text never says "sent".
- **Nobody can fill another person's inbox.** One address of a list gets at most one
  confirmation email in 10 minutes and 3 in 24 hours. A refused repeat changes nothing
  in the table, and the link of the earlier email still works.
- **A confirmed person stays as they are.** A new subscribe of a confirmed address sends
  nothing and changes nothing, also not the name.
- **One email for two clicks.** Two subscribes of one address at the same time give one
  confirmation email. The check and the write are one SQL statement.
- **Confirmation links.** The token has 256 random bits. The table holds only its keyed
  digest. It works for 7 days (2 to 30, `sql::ConfirmPolicy`). A newer email makes the
  older link stop working. A second use of a used link says "already confirmed", not
  "expired".
- **Opening a link changes nothing.** Mail scanners open links. The link opens a page
  with a button, and only the `POST` of the button changes the row. For a `GET`, the
  crate gives no statement that writes (`Error::NotPost`).
- **Unsubscribe links.** The token is the subscriber id with an HMAC-SHA256 signature.
  The key comes from your 32-byte master key, only for this purpose, and the signature
  covers the list name. It is compared in constant time. The table holds no usable
  token. A repeat is a success.
- **An old link never acts on another person.** Ids come from `AUTOINCREMENT`, so an
  id is never used again after a delete. Unsubscribe clears the confirmation token, so
  an old confirmation link never subscribes the person again.
- **Each statement uses an index without statistics** (D1 runs no `ANALYZE` by itself).
  The example checks the plans with and without statistics.
- **No secret in logs.** Keys, tokens, requests, statements and the email have no
  `Debug`. No error holds an address, a name, a token or a key.

## What the table keeps

One row for each address of each list: the address in lowercase, an optional name, the
state (`pending`, `confirmed`, `unsubscribed`), the version of the consent text that the
person saw, a short source name (for example `footer`), the times of each step, and the
times of the last three confirmation emails.

The address is stored readable, because your app must send to it. Protect the database
as personal data. A request to be forgotten deletes every row of the address
(`sql::forget`).

## Use it in a Worker with D1

1. **Schema.** Put `newsletter::sql::SCHEMA` in a D1 migration. Do not change a
   migration after it ran; add a new one.
2. **Keys.** `let keys = NewsletterKeys::new(&master)?;` with the app's 32-byte master
   key (for example the one of `passwordless-auth`: the salt and the labels differ).
3. **Time.** Every `now` is Unix **seconds**: on a Worker
   `let now = (js_sys::Date::now() / 1000.0).floor() as i64;`. Milliseconds are refused.
4. **Subscribe** (`POST` of your form). Check the origin and read the form with
   `forms`, and limit requests per client with `rate-limit`. Then:

   ```rust
   use newsletter::{SUBSCRIBE_ANSWER, Subscription, sql::{self, SubscribeDecision}};

   let request = Subscription::new("news", &email, name.as_deref(), "2026-12-v1", "footer")?;
   let subscribe = sql::subscribe(&keys, &request, now)?;
   // run_one: your driver runs ONE statement and returns its rows.
   let rows = run_one(&subscribe.statement()).await.map(|rows| rows.len()).map_err(|_| ());
   match subscribe.decide(rows) {
       SubscribeDecision::SendConfirmation(token) => { /* the email of step 5 */ }
       SubscribeDecision::NothingToSend => {}
       SubscribeDecision::Unavailable => { /* "We could not save your request. Try again later." */ }
   }
   // Then show SUBSCRIBE_ANSWER (not for Unavailable).
   ```

   `decide` takes the subscribe, so the token exists for you only when the row holds
   its digest.
5. **The confirmation email.** `newsletter::confirmation_email(&Confirmation { brand,
   origin, page_url, token: &token, policy: ConfirmPolicy::DEFAULT, texts: &ENGLISH })`
   gives the subject, the text and the HTML. The link is `<page_url>?t=<token>`. The
   brand and the URLs have the rules of `passwordless-email`: HTTPS on your configured
   origin, never taken from a `Host` header. For another language, give your own
   `Texts` (`{brand}` and `{days}` are filled in). The email has no unsubscribe link,
   because the person is not on the list yet. Send it with `mail-delivery`. If the send
   fails, the visitor can try again after 10 minutes.
6. **The confirm page** (`GET <page_url>?t=…`): `ConfirmLink::read(query)?`, then show a
   page with `<form method="post"><button>Confirm</button></form>`. A form without
   `action` posts to the same URL, so the token stays in the URL and never goes into a
   field. Send `Referrer-Policy: no-referrer` and `Cache-Control: no-store`.
7. **The confirm button** (`POST` of the same URL): `sql::confirm(&keys, "news", &link,
   method, ConfirmPolicy::DEFAULT, now)?`. Run `confirm.statements()` as **one** D1
   `batch`, count the rows of each result, and give the counts in order to
   `confirm.decide(Ok(&counts))`. Show "You are on the list" (`Confirmed`), "You are
   already on the list" (`AlreadyConfirmed`), or "This link does not work any more.
   Subscribe again to get a new one." (`LinkDoesNotWork`).
8. **Each newsletter email.** `keys.unsubscribe_url("news", id, page_url)?` for each
   person (the `id` column), and `newsletter::unsubscribe_headers(&url)?` for the two
   headers `List-Unsubscribe` and `List-Unsubscribe-Post`. Also put the link in the text
   of the email, where people can see it.
9. **The unsubscribe page** (`GET`): `UnsubscribeLink::read(&keys, "news", query)?`, then
   a page with `<form method="post"><button>Unsubscribe</button></form>`. A bad link
   gives `Error::InvalidLink`: show "This link does not work".
10. **The unsubscribe `POST`** (the button, or the mail app): read the link the same way,
    then run `sql::unsubscribe(&link, method, now)?` as one statement. Answer `200` with
    the page "You are unsubscribed", never a redirect.
11. **Care.** `sql::confirmed_page(list, after_id, limit)` reads the confirmed people in
    pages of at most 1 000, by id: give it the last id of the page before.
    `sql::count_by_state(list)` counts all states in one statement.
    `sql::forget(address)` deletes an address from every list. `sql::prune(now)` from a
    cron trigger deletes pending rows after 30 days.

The D1 adapter binds `Value::Null` as `null`, `Value::Integer` as a JavaScript number
(all integers are below 2^53), `Value::Text` as a string and `Value::Blob` as a
`Uint8Array`. The `newsletter-sqlite` example is a complete host on SQLite.

## Why the unsubscribe `POST` has no same-origin check

The one-click `POST` of a mail app (RFC 8058) comes from another origin, has no
cookies, and has the body `List-Unsubscribe=One-Click` as `multipart/form-data` or
`application/x-www-form-urlencoded`. A same-origin check would refuse it. The crate
does not read the body; the signed link alone says who unsubscribes.

This is safe because the only thing that the `POST` can do is unsubscribe the one person
whose link it is, and only a person who has the link can make it. A page on another
site cannot make a valid link. The worst case is that someone who has a copy of a
person's email unsubscribes that person, and the person can subscribe again.

## Gmail and other mail apps

Gmail asks senders of more than 5 000 messages a day for one-click unsubscribe, and a
visible unsubscribe link in the message (support.google.com/a/answer/81126). The DKIM
signature of each email must cover the headers `List-Unsubscribe` and
`List-Unsubscribe-Post` (RFC 8058, section 4). Your newsletter service signs the email;
check that it signs these two headers.

## What the host must do itself

- Read the form with `forms` (the same origin, the trap field, the stamp) and limit
  subscribes per client and per network with `rate-limit`. The crate limits emails per
  address, not requests per visitor.
- Keep the master key secret and the same. Send the newsletter with a service that
  permits it, only to `sql::confirmed_page` rows, with the link and headers of step 8.
- Show the pages of steps 6 and 9 with a button; never change a row on a `GET`.
- Run `sql::prune` from a cron trigger. Run `sql::count_by_state` on an admin page, not
  on each request: it reads one index entry for each row of the list.
- Write the consent text, and change its version (for example `2026-12-v1`) when the
  text changes. The table keeps the version, not the text.

## Risks you accept

1. **A change of the master key breaks the links in old emails.** Unsubscribe links in
   emails that people already have stop working, and so do open confirmation links.
   If you must change the key, keep the old key for unsubscribe: read each link with
   the new keys first and then with the old ones. Until then, people can still
   unsubscribe with the link in the newest email, and you must remove addresses by hand
   when they ask by email.
2. **The limits are per list.** One address can get 3 confirmation emails a day from
   each list of the app. Keep the number of lists small, or count per address in your
   app.
3. **A forget also forgets the limits.** After a forget, the address can get new
   confirmation emails at once. The request limit of `rate-limit` still applies.
4. **The answer can hide a failed send.** When the row is written and the email then
   fails, the visitor sees `SUBSCRIBE_ANSWER` and gets no email. They can try again
   after 10 minutes. Log the failed send.
5. **A forwarded email can unsubscribe.** The unsubscribe link is in every newsletter
   email; a person who gets a forwarded copy can use it.
6. **A stranger can make an unsubscribed person pending.** The person gets one
   confirmation email (within the limits) and stays off the list unless they confirm.

## Sizes and rows read

Measured on 2026-12-23, locally (Rust 1.99, release with LTO and `opt-level = 3`):

- A `cdylib` for `wasm32-unknown-unknown` that subscribes, writes the confirmation email,
  confirms, and makes and reads an unsubscribe link: 340 406 B raw, 118 411 B gzip -9.
  A large part is the `url` crate (with its IDNA tables), which `passwordless-email`
  also uses.
- Rows read on SQLite 3.54 (`.scanstats`) with 100 000 rows in three lists: subscribe 1
  (the unique index), each confirm statement 1, unsubscribe 1, a page of 1 000 rows 1 000,
  a count of a list of 33 300 rows 33 300, a forget 1 per row of the address, a prune 1
  per deleted row. Not measured on D1.
- The CPU time on a deployed Worker is not measured yet.

## Build and test

```sh
cargo test -p newsletter -p newsletter-sqlite
cargo clippy --lib --target wasm32-unknown-unknown -p newsletter -- -D warnings
```
