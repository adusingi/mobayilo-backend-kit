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
terms (www.zoho.com/zeptomail/terms.html, read on 2026-12-23) say:

> You agree not to use the Email Channel for sending mass emailing campaigns, including
> but not limited to marketing emails, promotional emails and newsletters. You may only
> use the Email Channel to send transactional email communications — communications that
> facilitate an already agreed-upon transaction or that update a customer about an ongoing
> transaction, such as welcome emails, order confirmations and password-reset emails.

Use a service that permits newsletters, and give it the confirmed addresses and the
unsubscribe link of each person.

The confirmation email is one message that one person asked for. The terms do not name
it: it is not a mass campaign, but the subscription is not yet an agreed-upon
transaction. Ask Zoho before you send it with ZeptoMail.

## What it guarantees

- **One answer for every visitor.** After a subscribe, show the same text in every case
  (`newsletter::SUBSCRIBE_ANSWER`):

  > If this address is not on the list yet, we sent a link to confirm it.

  A new address, a pending one, an unsubscribed one, a confirmed one and a refused
  repeat all get this text. A different text ("you are already subscribed") tells a
  stranger who is on your list. Only a storage failure has its own text, and that
  text never says "sent".
- **The same time for every visitor.** Show the answer first and send the confirmation
  email after it (`ctx.wait_until` on a Worker). If you send first, a slow answer tells a
  stranger "this address is not confirmed". What stays: the subscribe statement writes a
  row in some cases and not in others, so its storage time can differ a little. This
  difference was not measured.
- **One inbox is one subscriber.** The row of a list is keyed by the inbox
  (`Subscription::mailbox`): the address in lowercase without a `+tag`, and for
  `gmail.com` and `googlemail.com` also without dots and as `gmail.com`. So
  `A.Na+news@GoogleMail.com` and `ana@gmail.com` are one row, with one token and one
  set of limits. The row keeps the address of the newest confirmation email, and the
  newsletter goes to it. An address with nothing before the `+` is refused.
- **Few confirmation emails to one inbox.** One inbox of a list gets at most one
  confirmation email in 10 minutes and 3 in 24 hours, and after an unsubscribe at most
  one in 7 days. A refused repeat changes nothing in the table, and the link of the
  earlier email still works. What stays possible: other mail providers have their own
  alias rules (for example a `-tag` or dots that the provider ignores), and a domain
  that accepts every address (a catch-all) has many inboxes for one person. Each such
  form is its own row with its own limits; the request limit of `rate-limit` still
  applies.
- **A confirmed person stays as they are.** A new subscribe of a confirmed inbox sends
  nothing and changes nothing, also not the name.
- **The person who has the inbox decides.** The name of the subscribe is only a
  suggestion. The confirm page shows it in a field that the person can change, and the
  consent sentence of your app. The confirm writes the name and the consent version of
  that page, so a stranger who typed the address decides neither. The email also says in
  one sentence what the person agrees to (`Texts::agreement`).
- **One email for two clicks.** Two subscribes of one inbox at the same time give one
  confirmation email. The check and the write are one SQL statement.
- **Confirmation links.** The token has 256 random bits. The table holds only its keyed
  digest. It works for 7 days (2 to 30, `sql::ConfirmPolicy`). A newer email makes the
  older link stop working. A second use of a used link says "already confirmed", not
  "expired".
- **Opening a link changes nothing.** Mail scanners open links. The link opens a page
  with a button, and only the `POST` of the button changes the row. For a `GET`, the
  crate gives only a read (`sql::confirm_page`) and no statement that writes
  (`Error::NotPost`).
- **Unsubscribe links.** The token is the subscriber id with an HMAC-SHA256 signature.
  The key comes from your 32-byte master key, only for this purpose, and the signature
  covers the list name. It is compared in constant time. The table holds no usable
  token. The reader accepts what a mail service or a copy can do to a link: it
  percent-decodes, accepts upper-case hexadecimal, and removes white space at both ends.
  A second `t`, also as `%74`, is refused.
- **An unsubscribe stays.** An unsubscribed row stays `unsubscribed` when somebody
  subscribes the address again; only the confirm of a new email makes it `confirmed`.
  The prune never deletes it, so the record of the "no" stays.
- **An old link never acts on another person, and says what happened.** Ids come from
  `AUTOINCREMENT`, so an id is never used again after a delete. Unsubscribe clears the
  confirmation token, so an old confirmation link never subscribes the person again.
  The link of a deleted row says "This link is from an older subscription. Use the link
  in your newest email.", not "You are unsubscribed".
- **One header line.** Every URL of `unsubscribe_url` fits in one header line of RFC
  5322 (998 characters with `List-Unsubscribe: `): the page URL has at most 894 bytes
  after its encoding (`MAX_PAGE_URL_BYTES`). `unsubscribe_headers` refuses a longer URL,
  a user, a fragment and any byte that is not ASCII.
- **Each statement uses an index without statistics** (D1 runs no `ANALYZE` by itself).
  The example checks the plans with and without statistics.
- **No secret in logs.** Keys, tokens, requests, statements and the email have no
  `Debug`. No error holds an address, a name, a token or a key.

## What the table keeps

One row for each inbox of each list: the inbox (`mailbox`), the address of the newest
confirmation email in lowercase, an optional name, the state (`pending`, `confirmed`,
`unsubscribed`), the version of the consent text that the person confirmed, a short
source name (for example `footer`), the times of each step, and the times of the last
three confirmation emails.

The address is stored readable, because your app must send to it. Protect the database
as personal data. A request to be forgotten deletes every row of the inbox, by any of
its aliases (`sql::forget`).

## Use it in a Worker with D1

1. **Schema.** Put `newsletter::sql::SCHEMA` in a D1 migration. Do not change a
   migration after it ran; add a new one.
2. **Keys.** `let keys = NewsletterKeys::new(&master)?;` with the app's 32-byte master
   key (for example the one of `passwordless-auth`: the salt and the labels differ).
3. **Time.** Every `now` is Unix **seconds**: on a Worker
   `let now = (js_sys::Date::now() / 1000.0).floor() as i64;`. Milliseconds are refused.
4. **Subscribe** (`POST` of your form). Check the origin and read the form with
   `forms`, and limit requests per client and per network with `rate-limit` (a minute
   limit). After every check of the input, run `forms::sql::record` for this form as one
   D1 batch (a daily limit: one send per stamp, and a number per client, per network and
   for the form in 24 hours). Answer `AlreadySent` and `LimitReached` with the form again,
   and never run the subscribe after them. The record never sees the address, so its
   answer is the same for every address. The source is a constant of your app for this
   form, never a form value. Then:

   ```rust
   use newsletter::{SUBSCRIBE_ANSWER, Subscription, sql::{self, SubscribeDecision}};

   let request = Subscription::new("news", &email, name.as_deref(), "footer")?;
   let subscribe = sql::subscribe(&keys, &request, now)?;
   // run_one: your driver runs ONE statement and returns its rows.
   let rows = run_one(&subscribe.statement()).await.map(|rows| rows.len()).map_err(|_| ());
   match subscribe.decide(rows) {
       SubscribeDecision::SendConfirmation(token) => {
           // Answer first; send the email of step 5 after the answer:
           // ctx.wait_until(async move { /* confirmation_email + mail-delivery */ });
       }
       SubscribeDecision::NothingToSend => {}
       SubscribeDecision::Unavailable => { /* "We could not save your request. Try again later." */ }
   }
   // Show SUBSCRIBE_ANSWER (not for Unavailable).
   ```

   `decide` takes the subscribe, so the token exists for you only when the row holds
   its digest. Send the email to `request.address()`.
5. **The confirmation email.** `newsletter::confirmation_email(&Confirmation { brand,
   origin, page_url, token: &token, policy: ConfirmPolicy::DEFAULT, texts: &ENGLISH })`
   gives the subject, the text and the HTML. The link is `<page_url>?t=<token>`. The
   brand and the URLs have the rules of `passwordless-email`: HTTPS on your configured
   origin, never taken from a `Host` header. For another language, give your own
   `Texts` (`{brand}` and `{days}` are filled in; `agreement` is the sentence of what the
   person agrees to). The email has no unsubscribe link, because the person is not on
   the list yet. Send it with `mail-delivery`, after the answer of step 4. If the send
   fails, the visitor can try again after 10 minutes.
6. **The confirm page** (`GET <page_url>?t=…`): `ConfirmLink::read(query)?`, then
   `sql::confirm_page(&keys, "news", &link, ConfirmPolicy::DEFAULT, now)?`. Run its one
   statement, map each row to `(confirmed, name)` and give them to `page.decide(Ok(rows))`:
   - `Ask { name }`: a page with
     `<form method="post">`, a name field filled with `name` (the person can change or
     clear it), your consent sentence, and a "Confirm" button. A form without `action`
     posts to the same URL, so the token stays in the URL and never goes into a field.
     A form that must have an `action` (for example the HTML of `forms`) uses
     `<page_url>?t=<link.as_hex()>`: the token that was read, and no other field of the
     URL.
   - `AlreadyConfirmed`: "You are already on the list."
   - `LinkDoesNotWork`: "This link does not work any more. Subscribe again to get a new
     one."

   Send `Cache-Control: no-store` and `Referrer-Policy: strict-origin` on the pages of
   steps 6, 7, 9 and 10. `strict-origin` sends only the origin, never the token. Do not use
   `no-referrer`: Chromium then sends `Origin: null` with the button, and the same-origin
   check of step 7 refuses it.
7. **The confirm button** (`POST` of the same URL): check the origin and read the name
   field with `forms`, then `let consent = Consent::new(name.as_deref(), "2026-12-v1")?;` with the version of
   the consent sentence that the page showed (a constant of your app, never a form
   value), and `sql::confirm(&keys, "news", &link, &consent, method,
   ConfirmPolicy::DEFAULT, now)?`. Run `confirm.statements()` as **one** D1 `batch`,
   count the rows of each result, and give the counts in order to
   `confirm.decide(Ok(&counts))`. Show "You are on the list" (`Confirmed`), "You are
   already on the list" (`AlreadyConfirmed`), or "This link does not work any more.
   Subscribe again to get a new one." (`LinkDoesNotWork`). `Error::InvalidName` of
   `Consent::new` is a mistake in the field: show the page again with a text that says so.
   To know that the person read the current sentence, the page can also carry its version
   in a hidden field: when the field is not the constant, write nothing and show the page
   again with the current sentence. Compare the field only; give the constant to
   `Consent::new`.
8. **Each newsletter email.** `keys.unsubscribe_url("news", id, page_url)?` for each
   person (the `id` column), and `newsletter::unsubscribe_headers(&url)?` for the two
   headers `List-Unsubscribe` and `List-Unsubscribe-Post`. Also put the link in the text
   of the email, where people can see it.
9. **The unsubscribe page** (`GET`): `UnsubscribeLink::read(&keys, "news", query)?`, then
   a page with `<form method="post"><button>Unsubscribe</button></form>`. A bad link
   gives `Error::InvalidLink`: show "This link does not work".
10. **The unsubscribe `POST`** (the button, or the mail app): read the link the same way,
    then `sql::unsubscribe(&link, method, now)?`. Run `statements()` as **one** D1
    `batch` and give the counts to `decide`. Answer `200` with a page, never a redirect:
    "You are unsubscribed" for `Unsubscribed` and `AlreadyUnsubscribed`; "This link is
    from an older subscription. Use the link in your newest email." for
    `NoSuchSubscription` (the row was deleted by a forget). `Unavailable` is `503`.
11. **Care.** `sql::confirmed_page(list, after_id, limit)` reads the confirmed people in
    pages of at most 1 000, by id: give it the last id of the page before.
    `sql::count_by_state(list)` counts all states in one statement.
    `sql::forget(address)` deletes an inbox from every list. `sql::prune(now)` from a
    cron trigger deletes pending rows after 30 days.

In a Worker, [`worker-host`](../worker-host/README.md) (feature `newsletter`) runs the
statements (`d1::rows`, `d1::batch` and its `row_counts`). An adapter of your own binds `Value::Null` as `null`, `Value::Integer` as a JavaScript number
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

The Gmail sender guidelines (support.google.com/a/answer/81126, read on 2026-12-23) say:
"email senders who send more than 5,000 messages per day to Gmail accounts must meet
the requirements in this section", and among them: "Marketing messages and subscribed
messages must support one-click unsubscribe, and include a clearly visible unsubscribe
link in the message body." Count the messages to Gmail accounts, not all messages; one
click is good practice below the limit too. The DKIM signature of each email must cover
the headers `List-Unsubscribe` and `List-Unsubscribe-Post` (RFC 8058, section 4). Your
newsletter service signs the email; check that it signs these two headers.

## What the host must do itself

- Read the form with `forms` (the same origin, the trap field, the stamp) and limit
  subscribes per client and per network with `rate-limit` (a minute limit) AND with
  `forms::sql::record` (a daily limit, step 4). The crate limits emails per inbox, not
  requests per visitor.
- Answer the subscribe first and send the confirmation email after the answer.
- Keep the master key secret and the same. Send the newsletter with a service that
  permits it, only to `sql::confirmed_page` rows, with the link and headers of step 8.
- Show the pages of steps 6 and 9 with a button; never change a row on a `GET`.
- Run `sql::prune` from a cron trigger. Run `sql::count_by_state` on an admin page, not
  on each request: it reads one index entry for each row of the list.
- Write the consent text for the confirm page, and change its version (for example
  `2026-12-v1`) when the text changes. The table keeps the version, not the text.
  The source and the consent version are constants of your app, never form values.

## Risks you accept

1. **A change of the master key breaks the links in old emails.** Unsubscribe links in
   emails that people already have stop working, and so do open confirmation links.
   If you must change the key, keep the old key for unsubscribe: read each link with
   the new keys first and then with the old ones. Until then, people can still
   unsubscribe with the link in the newest email, and you must remove addresses by hand
   when they ask by email.
2. **The limits are per list and per inbox key.** One inbox can get 3 confirmation
   emails a day from each list of the app. Keep the number of lists small. The aliases
   of providers other than Gmail, and catch-all domains, are separate keys (see "Few
   confirmation emails to one inbox").
3. **A forget also forgets the limits.** After a forget, the address can get new
   confirmation emails at once. The request limit of `rate-limit` still applies.
4. **The answer can hide a failed send.** When the row is written and the email then
   fails, the visitor sees `SUBSCRIBE_ANSWER` and gets no email. They can try again
   after 10 minutes. Log the failed send.
5. **A forwarded email can unsubscribe.** The unsubscribe link is in every newsletter
   email; a person who gets a forwarded copy can use it.
6. **A stranger can send an unsubscribed person a confirmation email.** At most one in
   7 days, counted from the emails after the unsubscribe: at most 5 in 30 days (days
   0, 7, 14, 21 and 28), 53 in a year. The row stays `unsubscribed` and gets nothing
   else unless the person confirms.
7. **A stranger chooses the suggested name and the `+tag`.** The confirm page shows the
   name that the newest subscribe typed; a person who confirms without reading keeps it.
   The address of the row is the one of the newest email, also its `+tag`.
   At most mail providers `ana+x@` and `ana@` are one inbox. At a provider where they are
   two people, only one of them can be on a list.
8. **The ids show how busy the form is.** Every subscribe takes an id, also a refused
   one (measured on SQLite and on local D1). A subscriber sees the id in the unsubscribe
   link, so two links show roughly how many subscribes the form got between them.
9. **A few IP addresses can close the form for the day.** The daily limit of the form
   counts every send. A person with a few networks can reach it (with the numbers of the
   starter, 5 networks at 40 sends each), and then nobody can subscribe until the oldest
   sends are 24 hours old (the same risk as in `forms`).
   Choose the numbers for your traffic, and watch the log for `LimitReached`.
10. **The limits do not stop all abuse.** They bound the emails of one day; they do not
    stop a stranger who sends a subscribe for a new address of a victim now and then,
    from many networks, below each limit. The limits per inbox (risk 2) bound what one
    inbox gets.

## Sizes and rows read

Rows read and written on **local D1** (wrangler 4.176.2, `meta.rows_read` and
`meta.rows_written`, measured on 2026-12-23 after the fixes of review 24, the exact
statements and values of the crate, one list with two rows). Remote D1 can differ.

| Path | Rows returned | `rows_read` | `rows_written` |
| --- | --- | --- | --- |
| subscribe, new inbox | 1 | 3 | 7 |
| subscribe, refused repeat (also a confirmed inbox) | 0 | 4 | 1 |
| subscribe, unsubscribed inbox, email sent | 1 | 4 | 3 |
| subscribe, unsubscribed inbox, refused | 0 | 4 | 1 |
| confirm page `GET` | 1 | 1 | 0 |
| confirm `POST`, batch | `[1, 1]` | 4 | 2 |
| confirm `POST` again, batch | `[0, 1]` | 3 | 0 |
| unsubscribe, batch | `[1, 1]` | 4 | 3 |
| unsubscribe again, batch | `[0, 1]` | 3 | 0 |
| unsubscribe of a deleted row, batch | `[0, 0]` | 3 | 0 |
| forget of one row | 0 | 1 | 1 |
| count of a list of 2 rows | 2 | 2 | 0 |

The host also runs the daily limits of `forms::sql::record` before the subscribe
(step 4). On local D1 that batch reads 6 rows and writes 6 for a new stamp on an empty
table, so one subscribe of a new inbox reads 9 rows and writes 13. Its count of the
form reads one index entry for each send of the last 24 hours (204 rows at 200 sends).

A refused subscribe writes one row on D1: the table does not change, but the next
`AUTOINCREMENT` value does, and D1 counts that write (100 000 rows written a day on the
Workers Free plan). So the ids are not dense (risk 8).

- A `cdylib` for `wasm32-unknown-unknown` that subscribes, writes the confirmation email,
  confirms, and makes and reads an unsubscribe link: 340 406 B raw, 118 411 B gzip -9
  (measured before the fixes of review 24; not measured again). A large part is the
  `url` crate (with its IDNA tables), which `passwordless-email` also uses.
- Rows read on SQLite 3.54 (`.scanstats`) with 100 000 rows in three lists: a page of
  1 000 rows reads 1 000, a count of a list of 33 300 rows reads 33 300, a prune 1 per
  deleted row (measured before the fixes of review 24).
- The CPU time on a deployed Worker is not measured yet.

## Build and test

```sh
cargo test -p newsletter -p newsletter-sqlite
cargo clippy --lib --target wasm32-unknown-unknown -p newsletter -- -D warnings
```
