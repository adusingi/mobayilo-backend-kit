---
type: Ticket
title: "21 — forms: public forms with spam protection"
description: A crate for contact and feedback forms — fields checked by one definition, a form in accessible HTML, and spam protection in layers that needs no account at another service.
x-wayfinder-type: task
x-wayfinder-status: resolved
x-wayfinder-blocked-by: ["20"]
generated: { by: "claude-code/claude-opus-5-6", at: "2026-12-23T01:53:27+09:00" }
---

# 21 — forms: public forms with spam protection

The owner asked for a form component in the kit and for protection against spam (2026-12-23).
The first consumer has a contact form with its own field checks and a daily limit in D1. This
crate makes those parts general and adds what is missing.

## Scope

The crate `forms` is logic only, like the other crates: no HTTP, no database, no clock. The app
sends the email with `mail-delivery` and counts the minute limits with `rate-limit`.

1. **One definition of a form.** A `const` list of fields: name, label, kind (one line, email
   address, text of many lines, choice, hidden value), required, shortest and longest length in
   characters, hint. A wrong definition (a name twice, shortest above longest) fails at build time
   or in one test call.
2. **Reading a `POST`.** From the urlencoded body, with a size limit. A field that comes twice
   refuses the form. Unknown fields are ignored. The answer is either the checked values or a list
   of errors, one for each field, with the typed values kept for the page. An email address is
   accepted only if `mail-delivery` accepts it as a reply-to address.
3. **The form as HTML.** Accessible and without JavaScript: a label for each field, hint and error
   tied with `aria-describedby`, `aria-invalid`, the focus on the first error, the correct
   `type`, `autocomplete`, `minlength` and `maxlength`. Every value is escaped. Class names
   have one prefix that the app chooses; the crate has no CSS, no inline style and no script, so a
   strict content security policy works. An app can also write its own HTML and take only the
   hidden fields.
4. **Spam protection in layers.** Each layer has a test that shows what it stops.
   - *Same origin:* the rule of `passwordless_auth::request_is_same_origin`. No dependency on that
     crate: a test keeps the two rules equal, as `display_rule_copy` does it.
   - *Trap field:* a field that people do not see and do not reach with the keyboard or a screen
     reader. Browsers and password managers must not fill it (name and attributes chosen for this).
   - *Signed stamp:* a hidden value with the time when the page was made, a random number and an
     HMAC-SHA256 with a key derived for this purpose from the 32-byte master key of the app, bound
     to the form name. Refused: a changed stamp, one of another form, a send faster than 3 seconds,
     and one older than 24 hours. The app can set both times. A too fast or too old send is not
     proof of a bot, so the page shows the values again with a new stamp.
   - *One send for each stamp, and daily limits*, in one guarded SQL statement for D1 and SQLite:
     by default 10 a day for one client, 30 for one network, 200 for the form. The table holds only
     keyed digests, the form name and the time. A second send of one stamp (a double click, a
     replay) is told apart from a reached limit, so the page can say "already sent". A storage
     failure sends nothing. A prune statement.
   - *Links:* the most links in a text field (default 2; the app can change it or turn it off).
     The error says so, so that a person can correct the text.
   - *Cloudflare Turnstile*, optional and off by default: the crate makes the Siteverify request and
     reads the answer (success, the expected host name and action); the app sends it. An unclear
     answer or a failure is its own result, and the app chooses. The README says that Turnstile
     needs a widget, a secret, a script of Cloudflare and two entries in the content security policy.
5. **Honest answers.** The app gets the reason of a refusal as a type. The README says what to show:
   never "sent" when nothing was sent, because a real person can lose a message.
6. **Text in an email subject:** use `mail_delivery::clean_display_text`; no second rule.
7. **The starter** gets a contact page with every layer except Turnstile, a migration, and its
   checks in the end-to-end test and in the browser test (with and without JavaScript).
8. README (what it guarantees, use it in a Worker with D1, risks you accept, sizes), CHANGELOG, the
   crate in the root README and in the CI list for wasm32. In `site/catalogue.py` the crate gets the
   status for work that is not released, with a plain line. No new version and no tag.

## Not in scope

File uploads, forms of several pages, storing messages, a filter that judges the words of a
message, CSS.

## Done when

- [x] Each layer has a test that fails without the layer
- [x] Two sends of one stamp at the same time, and parallel sends at a limit, are tested on real SQLite
- [x] Each count uses an index, without statistics
- [x] A person can use the form in the starter with the keyboard only and without JavaScript
- [x] No `Debug` output and no error holds a typed value, an address, a key or a stamp
- [x] All gates pass, and the starter end-to-end and browser tests

## Outcome

Built on branch `feat/forms` (worker of the CTO session, 2026-12-23).

- **Crate `crates/forms`** (logic only, builds for wasm32): the `const` definition
  (`Form::new` stops the build, `Form::try_new` gives the `DefinitionError`),
  `Form::receive` (size, a field twice, trap, stamp, fields, links), `Form::html` and
  `Form::hidden_fields`, `check_request` (same origin and size), `FormKeys` and the
  stamp, `sql::record` (a `Record` of two statements for one batch, read by
  `Record::decide`) / `sql::prune`, `Form::max_value_bytes`, and the optional
  `turnstile::siteverify` / `turnstile::read_siteverify`. 54 tests and 5 doc tests.
- **`examples/forms-sqlite`**: the statements on real SQLite with two connections: two
  sends of one stamp at the same time (25 rounds), 12 parallel sends at a limit of 3,
  the three limits, the 24-hour window, a replay at a limit, each combination of a known
  stamp and a reached limit (a replay writes 0 rows), the SQLite steps of a known stamp,
  two forms, the 7-day prune, the column checks, a storage failure, and the query plans
  without statistics and with `ANALYZE` on 200 000 rows. 14 tests.
- **Starter**: `/contact` with every layer except Turnstile and a minute limit of
  `rate-limit` (5 in 60 seconds, before the body is read), migration 0003, the prune in
  the cron, 62 new end-to-end checks (111 of 111) and 25 new browser checks (44 of 44,
  with JavaScript, with a trap filled by script, and with JavaScript off and the
  keyboard only).
- Each layer was turned off once (12 mutations: same origin, trap, MAC, form binding,
  too fast, too old, links, a field twice, the email rule, the Turnstile host name, one
  send per stamp, the client limit); each time a test failed.
- **Fix round of review 21** ([fixes](../reviews/21-fixes.md)): M1 to M4 and L1 to L4
  corrected; each corrected guard was turned off once (18 mutations), and its test
  failed.

Decisions and deviations:

1. **One batch of two statements tells a replay from a limit** (after review 21; the
   first version had an upsert and a `replays` column, which wrote a row for each
   replay): the guarded insert with `ON CONFLICT DO NOTHING`, then a query of the stamp.
   A replay and a refusal write nothing; the table has the columns that the ticket
   names.
2. **Form names have at most 32 bytes**, the limit of a Turnstile action, so the form
   name is always a valid `data-action`.
3. **The prune always keeps 7 days** (the longest age that any policy allows; after
   review 21), so a used stamp cannot come back after its row is gone.
4. **The `Turnstile::Unclear` rule**: `success` with a status other than 200, an error
   code other than the three codes of the token, no code, or an answer that cannot be
   read. Turnstile is not in the starter (as the ticket says).
5. The starter shows the values again with a new stamp also for "already sent", "limit
   reached", "unavailable" and an unknown send, so that a person does not lose the
   text. The mail adapter of the starter got `send_message`.

Not verified: `data-lpignore` (LastPass) and `data-bwignore` (Bitwarden) were not found
in their makers' documentation (the README says "not confirmed"; `data-1p-ignore` and
`data-form-type="other"` are confirmed), and no real password manager was tested;
Turnstile was not called (only its documented answer shapes and test keys as
constants); the rows read of the batch on D1 (the review measured the insert); the
minute limit and the CPU time on a deployed Worker.
