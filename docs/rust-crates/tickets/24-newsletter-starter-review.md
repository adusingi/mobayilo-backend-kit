---
type: Ticket
title: "24 — newsletter in the starter, and review of tickets 22 and 23"
description: A newsletter page in the example Worker with every step on D1, an end-to-end test, and an independent review of the checkbox and the newsletter crate.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["22", "23"]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-23T15:19:33+09:00" }
---

# 24 — newsletter in the starter, and review of tickets 22 and 23

## Scope

1. The starter: a form with `forms` (name, email, consent box), the confirmation email in Mailpit, the
   confirm page, the unsubscribe page and the one-click `POST`, a migration, the prune in the cron.
2. End-to-end and browser tests of the complete path, also without JavaScript.
3. A review by a fresh agent that did not write the code, then the corrections.
4. The page of the crate on the site, at the release.

## Done when

- [x] A person can subscribe, confirm and unsubscribe in the starter
- [x] The review is done and its findings are corrected
- [x] The owner said yes to the release

## Outcome

The findings of [review 24](../reviews/24-newsletter-checkbox.md) are corrected in the
crate `newsletter` and its example `newsletter-sqlite` on branch `fix/newsletter-review`;
see [the fixes](../reviews/24-fixes.md). The box "The review is done and its findings are
corrected" stays open: the starter must still take the new API and send the confirmation
email after the answer (M3); the list is at the end of the fixes.

### Scope 1 and 2: the starter on the corrected crate (branch `feat/newsletter-starter`)

The starter takes the API of the fixes of review 24, and the decisions of the CTO
session:

- **Referrer.** Every page has `Referrer-Policy: strict-origin` (header and `<meta>`),
  also the confirm and the unsubscribe pages; `no-referrer` and the `Origin: null`
  exception of the wip are gone. The link pages keep `no-store` and
  `X-Robots-Tag: noindex`.
- **Confirm page.** `GET`: `ConfirmLink::read`, one read of `sql::confirm_page`, then
  `decide`. `Ask` shows the consent sentence, a name field filled with the name, the
  button and "If you did not ask for this, close this page." The name field is a second
  definition of `forms` (`newsletter_confirm`, one optional line of at most
  `MAX_NAME_CHARS`), with a stamp policy of 0 seconds to 24 hours. Its action is
  `/newsletter/confirm?t=<token that was read>`; for this the crate `newsletter` got one
  small public function, `ConfirmLink::as_hex` (test, README, CHANGELOG). The `POST` uses
  `forms::check_request`, then `Consent::new(name, CONSENT_VERSION)` and the batch of
  `sql::confirm`. A refusal that keeps the entry, a bad name and a storage failure show
  the page again with the value and a new stamp.
- **Consent.** `CONSENT_TEXT` and `CONSENT_VERSION` are in `newsletter_confirm.rs`; the
  box of the subscribe form has the same sentence.
- **Send after the answer.** The subscribe answers `SUBSCRIBE_ANSWER`; the build and the
  send run in `ctx.wait_until` (`src/routes/newsletter_mail.rs`). A failed build or send
  is one log line without the address and the token.
- **Unsubscribe.** One D1 batch and `decide`; `NoSuchSubscription` has its own text;
  `200` for three decisions, `503` for `Unavailable`; no redirect, no same-origin check
  (a comment says why), no request limit.
- **Network limit.** `rate-limit` has `check_network` and `Key::Network` (test first,
  README, CHANGELOG "Unreleased" with the upgrade line); `network_refused` is gone.
- **Migration.** `0004_newsletter.sql` is the present `SCHEMA`; the build check stays.

Checks (2026-12-23): `scripts/e2e.sh` 255 of 255 (local D1, Mailpit 1.31.4, a slow
mail provider of 3 s: the answer in less than 1.5 s, and the email arrives);
`scripts/browser.sh` 127 of 127 (Chromium 161, also at 390 and 1440 pixels, with
screenshots). Each of five guards was turned off alone and the e2e failed, then the file
was restored with `git checkout`: the same-origin check of the confirm ("a cross-site
confirm is refused"), the client limit ("the 6th subscribe of one client"), the network
limit ("the 21st subscribe of one network"), `wait_until` ("the answer took less than
1.5 s"), and the build check of the migration (with the old migration of the wip the
build fails; without the check, "subscribe" gets 503). The Worker is 833 889 B raw and
295 793 B gzip -9, against 755 079 B and 270 256 B before the newsletter (commit
`92d8ff7`, same toolchain).

Not verified: a deployed Worker (CPU time, the time difference that stays after
`wait_until`), remote D1, real mail clients for the one-click `POST`, Safari and
Firefox, a real screen reader.

### The recheck of review 24 (branch `fix/newsletter-recheck`)

The findings of [recheck 24](../reviews/24-newsletter-recheck.md) are corrected; see the
second part of [the fixes](../reviews/24-fixes.md). In short: the newsletter form has the
daily limits of `forms::sql::record` (20 for one client, 40 for one network, 200 in all)
in one D1 batch directly before the subscribe (R1); each send of the starter stops after
10 s with a log line, and the sign-in page tells a send that is not confirmed (R2);
risk 6 says at most 5 in 30 days and 53 in a year (R3); R4 is accepted without a
change; the confirm form carries the version of the consent sentence in a hidden field
(R5); the e2e checks the exact `+tag` address of the email and of the row (R6); headings
and fields fit at 320, 390 and 1440 pixels at 100 % and 200 % text size (R7).

Checks (2026-12-23): `scripts/e2e.sh` 293 of 293 (also a mail provider of 12 s: the
answer comes at once, the send is stopped after 10 s with its log line);
`scripts/browser.sh` 241 of 241 (Chromium 161). Nine guards were turned off one at a
time and a test failed each time (the list is in the fixes). The Worker is 838 461 B raw
and 297 738 B gzip -9. One subscribe of a new inbox reads 9 rows and writes 13 on local
D1. Not verified: the time limit on a deployed Worker, remote D1.

### Closed

The owner said yes to the release on 2026-12-23, on the condition that the checks find no
problem. The CTO session read every change and released it as 0.5.0.
