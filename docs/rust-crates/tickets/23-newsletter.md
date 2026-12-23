---
type: Ticket
title: "23 — newsletter: a list with confirmation and unsubscribe"
description: A crate for the subscribers of a newsletter — a list in D1 or SQLite, a confirmation by email (double opt-in), and unsubscribe links that work for a mail client and for a person.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["21"]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-23T15:19:33+09:00" }
---

# 23 — newsletter: a list with confirmation and unsubscribe

Yes of the owner on 2026-12-23. The next product to move to Rust has a newsletter form with a
confirmation email and no way to unsubscribe. The crate makes the complete path general.

## Scope

The crate `newsletter` is logic only, like the other crates: no HTTP, no database, no clock. The app
reads the form with `forms`, limits requests with `rate-limit`, and sends the confirmation email with
`mail-delivery`. `newsletter` does not depend on `forms` or `rate-limit`.

1. **The list.** One table for many lists (`list` name). A subscriber: the address in lowercase (unique
   in a list, accepted by the rule of `mail-delivery`), an optional name, a state (`pending`,
   `confirmed`, `unsubscribed`), the times of each step, the text version of the consent that the
   app gives, and a short source name. The address is stored readable, because the app must send to
   it; the README says so.
2. **Subscribe**, in one guarded SQL contract (D1 batch, one SQLite transaction):
   - a new, pending or unsubscribed address: a new confirmation token, and the answer "send the
     confirmation email";
   - at most one confirmation email in 10 minutes and 3 in 24 hours for one address, so nobody can
     fill the inbox of another person; a refused repeat changes nothing, and the earlier link stays
     valid;
   - a confirmed address: nothing is sent and nothing changes, also not the name;
   - **the visitor sees the same text in every case** ("If this address is not on the list yet, we sent
     a link to confirm it"). The README gives this text, and says that a different answer tells a
     stranger who is on the list. An unsubscribed person becomes confirmed only with a new
     confirmation.
   - A storage failure is its own result: nothing is sent, and the page does not say "sent".
3. **Confirm.** The token has at least 192 random bits. Only a digest is stored. It is valid for 7 days
   (the app can change it). The link opens a page with a button, and the `POST` confirms: mail
   scanners open links, and a `GET` must change nothing. A second use of the same link says
   "already confirmed", not "expired".
4. **Unsubscribe.** The link must work for as long as emails exist, without sign-in. The token is the
   subscriber id with an HMAC-SHA256 by a key derived for this purpose from the 32-byte master key,
   bound to the list, compared in constant time. The database holds no usable token.
   - `GET`: a page with a button, and nothing changes.
   - `POST` from that page, and the one-click `POST` of a mail client (RFC 8058): the body
     `List-Unsubscribe=One-Click` as multipart or urlencoded, no cookies, another origin, and the
     answer is not a redirect. So this route has no same-origin check; the README says why that is
     safe.
   - The crate gives the values of the headers `List-Unsubscribe` and `List-Unsubscribe-Post`.
   - A repeat is a success. A change of the master key breaks the links in old emails: a named risk,
     with what the app can do.
5. **Send and care.** Statements to read the confirmed subscribers in pages (by id, with a limit), to
   count by state, to delete one person completely (a request to be forgotten), and to prune pending
   rows after 30 days (never younger than the validity of a token).
6. **The confirmation email.** A subject, text and HTML in simple English, with the brand, the link and
   the sentence "If you did not ask for this, ignore this email." It takes texts of the app for
   another language. Rules for the brand and URL as in `passwordless-email`; no unsubscribe link in it,
   because the person is not on the list yet.
7. `examples/newsletter-sqlite`: the statements on real SQLite, with requests at the same time, query
   plans, and rows read.

## What the README must say plainly

- **The crate does not send the newsletter.** ZeptoMail does not permit it: its terms forbid
  "sending mass emailing campaigns, including but not limited to marketing emails, promotional emails
  and newsletters" (www.zoho.com/zeptomail/terms.html, read on 2026-12-23). For the newsletter the app
  needs a service that permits it. The confirmation email is one message that a person asked for; the
  terms do not name it, so an app owner asks Zoho.
- Gmail asks for one-click unsubscribe from senders of more than 5 000 messages a day
  (support.google.com/a/answer/81126). DKIM must cover the two headers (RFC 8058, section 4).
- What the host must do itself, and the risks.

## Not in scope

Writing or sending newsletters, statistics of opened emails, import of a list, segments, a page in the
starter (ticket 24).

## Done when

- [x] Each rule above has a test that fails without it
- [x] Two requests for one address at the same time cause one email, on real SQLite
- [x] A `GET` never changes a row
- [x] Each statement uses an index, without statistics
- [x] No `Debug` output and no error holds an address, a name, a token or a key
- [x] README, CHANGELOG, root README, CI list for wasm32, sizes, and the catalogue of the site ("in progress")
- [x] All gates pass

## Outcome

Branch `feat/newsletter`. The crate `crates/newsletter` and the example
`examples/newsletter-sqlite` (27 tests on a real SQLite file with two connections).

- **Subscribe** is one upsert (`sql::SUBSCRIBE`). The row keeps the times of the three newest
  confirmation emails (`sent_at_1` to `sent_at_3`), so "1 in 10 minutes, 3 in 24 hours" is an
  exact sliding window in the `WHERE` of `ON CONFLICT DO UPDATE`. A confirmed row and a refused
  repeat are not written (checked with `total_changes()`). `Subscribe::decide` takes the
  subscribe and gives the token only for one stored row.
- **Confirm** is a batch of `CONFIRM` and `FIND_CONFIRMED`, read by `Confirm::decide` like
  `forms::sql::Record`. The token digest stays after the confirm, so a second use is
  `AlreadyConfirmed`; unsubscribe clears it, so an old link never subscribes again.
- **Unsubscribe** tokens are `<id>.<HMAC-SHA256 hex>`, bound to the list, compared with
  `subtle`. Ids are `AUTOINCREMENT`. `confirm` and `unsubscribe` refuse every method but
  `POST` (`Error::NotPost`).
- Checks: 30 guard mutations, each one killed by a test. Plans checked with and without
  `ANALYZE` on 100 000 rows. Rows read measured with `sqlite3 .scanstats` (README).

Deviations and choices for review:

- The validity is 2 to 30 days (default 7); the prune keeps 30 days, so it never deletes a
  link that works.
- The send limits are per address **of a list**, not per address of the app (README risk 2).
- The unsubscribe `POST` does not read the body: the signed link is enough, and so both
  body encodings work without a multipart parser.
- On the confirm page, the button posts to the same URL (a form without `action`), so the
  token stays in the query and never goes into a form field.
- The crate gives no HTML for the two pages (ticket 24 has the starter pages); the README
  gives the texts.
- The HTTPS URL and brand checks are a small copy of the rules of `passwordless-email`
  (its `check` module is private); the display-text rule is the shared one of
  `mail-delivery`.
- Size: 340 406 B raw, 118 411 B gzip; much of it is `url` with its IDNA tables.

Not verified: anything on D1 (the upsert with `RETURNING` when `DO UPDATE WHERE` is false,
`AUTOINCREMENT`, `rows_read`), and the CPU time on a Worker.
