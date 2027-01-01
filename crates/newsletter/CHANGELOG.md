---
type: Changelog
title: newsletter changelog
description: Changes of the newsletter crate, newest first.
tags: [rust, newsletter, changelog]
generated: { by: "claude-code/claude-opus-5-6", at: "2027-01-01T19:21:52+09:00" }
---

# Changelog

## 0.7.0 — 2027-01-01

### Documentation

- In a Cloudflare Worker, the new crate `worker-host` does the connections, so the README points to
  it and not to an adapter to copy. No code change.

## 0.6.0 — 2026-12-23

No change; the version follows the workspace.

## 0.5.0 — 2026-12-23

### Added

- The crate: a newsletter list for D1 and SQLite, with a confirmation by email (double
  opt-in) and unsubscribe links. It does not send the newsletter.
  - `Subscription::new` checks the list name, the address (lowercase, accepted by
    `mail-delivery` as a recipient), an optional name and the source.
  - `sql::subscribe`: ONE guarded statement (`sql::SUBSCRIBE`). It writes a new or
    pending or unsubscribed row with a new token only while the address of the list got
    no confirmation email in 10 minutes and fewer than 3 in 24 hours. A confirmed row
    and a refused repeat are not written. `Subscribe::decide` gives the token only for
    a stored row. The visitor sees `SUBSCRIBE_ANSWER` in every case but a storage
    failure.
  - `sql::confirm`: a batch of two statements for a `POST` only, read by
    `Confirm::decide` (`Confirmed`, `AlreadyConfirmed`, `LinkDoesNotWork`,
    `Unavailable`). Tokens of 256 bits, stored as a keyed digest, valid 7 days by
    default (`ConfirmPolicy`, 2 to 30 days).
  - Unsubscribe: `NewsletterKeys::unsubscribe_url`, `UnsubscribeLink::read` (HMAC-SHA256
    of the id, bound to the list, compared in constant time), `sql::unsubscribe` for a
    `POST` only, and `unsubscribe_headers` for `List-Unsubscribe` and
    `List-Unsubscribe-Post` (RFC 8058).
  - `confirmation_email` with `ENGLISH` or the `Texts` of the app.
  - `sql::confirmed_page`, `sql::count_by_state`, `sql::forget`, `sql::prune`.
  - The example `newsletter-sqlite` runs every statement on real SQLite, with
    requests at the same time and the query plans with and without statistics.

### Corrected before this first release

Review 24 and its recheck gave these corrections. They tell why the crate works as it
does; there is no earlier release to upgrade from.

- **One inbox is one subscriber.** The schema has a column `mailbox`
  (`Subscription::mailbox`: lowercase, without a `+tag`; Gmail also without dots and as
  `gmail.com`), and `UNIQUE (list, mailbox)` replaces `UNIQUE (list, address)`. The
  subscribe writes the typed address with each new token. `sql::forget` deletes by
  mailbox (index `newsletter_subscribers_mailbox`). An address with nothing before the
  `+` is `Error::InvalidAddress`.
- **The person who has the inbox decides the name and the consent.**
  `Subscription::new(list, address, name, source)` has no consent version any more. The
  new `Consent::new(name, version)` holds the name field and the consent version of the
  confirm `POST`; `sql::confirm(keys, list, link, &consent, method, policy, now)` writes
  both. `consent` is `NULL` until the first confirm.
- **The confirm page reads before it asks.** `sql::confirm_page` and
  `sql::CONFIRM_PAGE`, with `ConfirmPage::decide` → `ConfirmPageDecision::Ask { name }`,
  `AlreadyConfirmed`, `LinkDoesNotWork`, `Unavailable`. It writes nothing.
  `ConfirmLink::as_hex` gives the token that was read, for the `action` of a confirm
  form that must be written (the starter writes its form with `forms`).
- **The email says what the person agrees to:** the new field `Texts::agreement`, with
  an English default.
- **An unsubscribe stays.** The subscribe never changes the state: an unsubscribed row
  gets the new token but stays `unsubscribed` until its confirm, which clears
  `unsubscribed_at`. After an unsubscribe, at most one confirmation email in 7 days
  (`sql::UNSUBSCRIBED_BETWEEN_SENDS_SECONDS`), counted only from emails after the
  unsubscribe. The prune therefore never deletes an unsubscribed row. Two table checks
  hold the states together.
- **The unsubscribe is a batch of two** (`sql::UNSUBSCRIBE`, `sql::FIND_UNSUBSCRIBED`):
  `sql::unsubscribe` gives an `Unsubscribe` with `statements()` and `decide()` →
  `UnsubscribeDecision::Unsubscribed`, `AlreadyUnsubscribed`, `NoSuchSubscription`,
  `Unavailable`. It also clears an open token of an unsubscribed row and keeps the first
  `unsubscribed_at`.
- **Tolerant links.** `ConfirmLink::read` and `UnsubscribeLink::read` percent-decode the
  names and the value, remove white space at both ends and accept upper-case
  hexadecimal. A second `t`, also as `%74`, is still refused.
- **One header line.** `MAX_URL_BYTES` is gone. `MAX_PAGE_URL_BYTES` (894, measured
  after the encoding of the URL) and `MAX_HEADER_URL_BYTES` (978) make
  `List-Unsubscribe: <URL>` at most 998 characters. `unsubscribe_headers` refuses a
  user, a password, a fragment and non-ASCII.
- README: send the email after the answer, the time difference that stays, the rows of
  each path on local D1, the complete quotes of ZeptoMail and Gmail, risks 2, 6, 7 and 8,
  and `Referrer-Policy: strict-origin` for the pages of the links (with `no-referrer`, the
  confirm button does not pass a same-origin check in Chromium).
- README after the recheck of review 24: step 4 and "What the host must do itself" ask
  for a minute limit and a daily limit (`forms::sql::record`); step 7 tells how to
  check the version of the consent sentence with a hidden field; risk 6 says at most 5
  confirmation emails in 30 days and 53 in a year; risks 9 and 10 are new (a few IP
  addresses can close the form for the day; what the limits do not stop); the rows of
  the record batch on local D1.
