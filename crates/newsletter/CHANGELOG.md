---
type: Changelog
title: newsletter changelog
description: Changes of the newsletter crate, newest first.
tags: [rust, newsletter, changelog]
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-23T10:52:36+09:00" }
---

# Changelog

## Unreleased

### Added

- The crate: a newsletter list for D1 and SQLite, with a confirmation by email (double
  opt-in) and unsubscribe links. It does not send the newsletter.
  - `Subscription::new` checks the list name, the address (lowercase, accepted by
    `mail-delivery` as a recipient), an optional name, the consent version and the
    source.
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
