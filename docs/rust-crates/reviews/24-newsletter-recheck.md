---
type: Review
title: "Recheck 24: the fixes of review 24, the newsletter pages of the starter, and check_network"
description: Independent recheck of the nine findings of review 24 in newsletter and newsletter-sqlite, of the newsletter pages, migration, cron and tests of the example Worker, and of check_network and Key::Network in rate-limit, with a model-based walk on real SQLite, timings and attacks on the local Worker, 21 guard mutations and a verdict per crate.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-23T13:56:29+09:00" }
---

# Recheck 24: the fixes of review 24, and the newsletter pages of the starter

Branch `docs/review-24b` at `81ff8fa`. Scope: the corrections of the nine findings of
[review 24](24-newsletter-checkbox.md) (see [the fixes](24-fixes.md)) in
`crates/newsletter` and `examples/newsletter-sqlite`; the newsletter pages of
`examples/worker-starter` (`/newsletter`, `/newsletter/confirm`,
`/newsletter/unsubscribe`), migration 0004, the cron and the tests; `check_network` and
`Key::Network` in `crates/rate-limit`; `ConfirmLink::as_hex`. I read
[ticket 22](../tickets/22-forms-checkbox.md), [ticket 23](../tickets/23-newsletter.md)
and [ticket 24](../tickets/24-newsletter-starter-review.md), then
`git diff 42825df...HEAD -- crates examples`, then the code as it is now. `site/` is out
of scope. I wrote none of this code.

Method. "Run" means that a command gave the output quoted; "reasoning" means that I did
not run it. Toolchain: rustc 1.99.1, wrangler 4.176.2 (the version of the starter),
Mailpit 1.31.4, Chromium of Playwright 1.66.1. All servers ran only on ports 8797, 9237,
18035, 11035 and 18036, and were stopped at the end. Throwaway files: one probe test
file in `examples/newsletter-sqlite/src/tests/` (a random walk against a model, and the
address forms), shell scripts and one Playwright script outside the repository, run
against the starter scripts `serve.sh`, `e2e-lib.sh` and `e2e-newsletter-lib.sh`. All
removed; the tree was clean before this file. Outside reads: the Cloudflare page of the
`Context` API (`waitUntil`).

## Gates

| Command | Result |
| --- | --- |
| `cargo test -p newsletter -p newsletter-sqlite -p rate-limit -p forms --locked` | Pass, 0 failed |
| `cargo clippy -p newsletter -p newsletter-sqlite -p rate-limit -p forms --all-targets --locked -- -D warnings` | Pass |
| `cargo fmt --check` (the three crates, and the starter) | Pass |
| `bash scripts/e2e.sh` in the starter (`npm ci` first) | Pass, 255 of 255 |

I did not run `scripts/browser.sh`, `cargo test --workspace`, `cargo audit` or
`cargo deny`.

## The nine findings of review 24

| Finding | State | Proof on the new code |
| --- | --- | --- |
| M1 — aliases of one inbox bypass the send limit | **Closed**, with a documented rest | Run: the probe of review 24 is now a test (7 Gmail forms, 1 email). My probe of 27 forms: `ana+a+b@gmail.com`, `ana.+x@gmail.com`, `ana+.x@gmail.com`, `ANA@GMAIL.COM`, `a.na+x@googlemail.com`, `a.n.a@gmail.com`, ` ana@gmail.com ` all give the mailbox `ana@gmail.com`; quotes, Unicode domains, a trailing dot, `..`, `+x@` and `.+x@` are `InvalidAddress`, also for `forget`; `forget` of each accepted form deletes the inbox. What stays (other providers, catch-all domains, `ana+x@` and `ana@` as two people) is named in the README, risks 2 and 7. |
| M2 — a stranger writes the name and the consent | **Closed**, with a rest (R4) | Run: the stranger's name is now only the default of the field. In the walk, the confirm writes only the name and the version of the `POST`; mutation `f` (keep the old name) is killed. The default of the button is still the stranger's text (R4). |
| M3 — the time of the answer tells "not confirmed" | **Closed** on the local Worker | Run, `POST /newsletter`, median of n requests in a random order, one client address each: fast Mailpit, n = 80 each: new 7.2 ms, pending 7.5 ms, confirmed 7.4 ms (p90 8.5, 8.8, 9.7). Mail provider of 3 s, n = 40 each: new 7.6 ms, pending 8.0 ms, confirmed 8.0 ms; all 52 emails arrived later. No difference that a stranger can read. Remote D1 not measured. |
| M4 — 3 emails a day to an unsubscribed person, and the prune | **Closed**, README number wrong (R3) | Run: the walk (below) never found two emails within 7 days to an unsubscribed person, and the prune never deleted an unsubscribed row. Mutations `d`, `e`, `i`, `j` killed. |
| L1 — an old link after a forget says "unsubscribed" | **Closed** | Run: the link of id 999 (never stored) on the local Worker: `200`, "This link is from an older subscription. Use the link in your newest email."; the walk checked 3 058 such answers against the model. |
| L2 — the reader refuses links that a mail service changed | **Closed** | Run on the local Worker: upper-case hexadecimal, `%20…%0A` around the token, fields before and after, and a fragment work, and the action keeps only the token; `t` twice, an empty second `t`, `;x=1`, `%2B` before the id and a path with `/` at the end are refused (`;` stays refused, decision 5 of the fixes). |
| L3 — a refused subscribe writes a row on D1 | **Closed** (text) | The README table and risk 8 say it. Not measured again. |
| L4 — a URL that cannot be one header line | **Closed** | Tests of 998 characters; mutation `r` (accept non-ASCII) killed. |
| L5 — the quotes leave out what matters | **Closed** (text) | Both sentences are in the README. I did not read the two pages again. |

### The walk through the states (run)

A throwaway test ran 60 seeds of 400 random steps (24 000 steps) on real SQLite, two
connections, against a model that I wrote from the README: two inboxes (four Gmail forms,
three `+tag` forms), a subscribe by a stranger or the person with any form and name (one
in five as two subscribes at the same second on the two connections), the person's
`GET` and `POST` of the newest or an older link, the person's unsubscribe with any id
that a newsletter ever showed, a forget by any form, a prune, and steps of 0 s to 31
days. After each step the rows (`id`, `address`, `name`, `state`, `consent`, token
present, `token_at`, the three send times, `confirmed_at`, `unsubscribed_at`) had to
equal the model. Outcomes: 4 495 emails sent, 914 of them to an unsubscribed row, 4 146
refused, 1 875 twin subscribes, 963 confirms, 1 383 already confirmed, 3 606 links that
did not work, 609 unsubscribes, 182 repeats, 3 058 old links.

```text
PROBE walk: 24000 steps … test result: ok. 1 passed; 0 failed
```

Every invariant held: nobody became `confirmed` without a `POST` of the newest token,
sent after the newest unsubscribe; no two emails to an unsubscribed person within 7
days; no statement failed on a table `CHECK`; an old link never acted on another row;
two subscribes at once gave one email.

## Findings

### R1 — Medium — the subscribe has only minute limits: one client can send 7 200 confirmation emails and write about 50 000 D1 rows a day

Place: `examples/worker-starter/src/limits.rs:21`–`33` (5 per client and 20 per network,
60 seconds, nothing per day); `examples/worker-starter/src/routes/newsletter.rs:108`–`118`;
`crates/newsletter/README.md:242`–`244` ("limit subscribes per client and per network
with `rate-limit`").

Proof (run, local Worker): one IPv4 client, 6 subscribes of new addresses at the start
of each of three minutes.

```text
DAILY one IPv4, 3 minute windows, 18 tries: 15 accepted, rows 15, emails 15
```

So one IPv4 address gets 5 a minute without end: 7 200 a day, each a new row and a
confirmation email to an address that it chose. The README table (local D1) gives 7
rows written per new inbox: 50 400 rows a day from one address. Two addresses use the
100 000 rows written a day of the Workers Free plan, which the README names. D1 is
shared, so sign-in and the contact form then fail too. The contact form (10 for one
client, 30 for one network, 200 in all a day) and sign-in (send limits of
`passwordless-auth`) have daily limits; the newsletter form has none. A host that
follows only the newsletter README does the same.

Effect: one client can use up the D1 writes of a Free-plan app for the day and send
thousands of unwanted emails a day from the sender's domain (cost, bounces and spam
reports against the ZeptoMail account).

Fix: a daily limit in D1 for the subscribe per client, per network and in all, as the
contact form has (`forms::sql` sends) or as the send limits of `passwordless-auth`;
name it in "What the host must do itself" of the newsletter README.

### R2 — Low — a send that hangs is cancelled after 30 seconds without a log line

Place: `examples/worker-starter/src/routes/newsletter_mail.rs:27`–`56` and
`examples/worker-starter/src/mail.rs:85` (the `fetch` has no time limit).

Proof (reasoning; local `wrangler dev` does not apply the limit): the Cloudflare page of
the `Context` API says "`ctx.waitUntil()` can extend execution for up to 30 seconds
after the response is sent" and "If any Promises have not settled after 30 seconds,
they are canceled." The send of the starter has no time limit, so when the mail API
answers after 30 s the task ends before the `match`, and none of the lines
"confirmation email not sent" is written. The platform warning goes to Workers Logs,
which the starter turns off.

Effect: the visitor gets no email and the owner sees nothing; this is the case that
README risk 4 ("Log the failed send") is for.

Fix: give the `fetch` an `AbortSignal` of about 10 seconds, so a slow provider ends in
`DeliveryOutcome::Unknown` and its log line.

### R3 — Low — README risk 6 says "about 4 in 30 days, 52 in a year"; the code allows 5 and 53

Place: `crates/newsletter/README.md:275`–`276`;
`examples/newsletter-sqlite/src/tests/comeback.rs:38`.

Proof (run): the crate's own test asserts `assert_eq!(sent, 5, "days 0, 7, 14, 21 and
28")` for 30 days, and the fixes record "5 in 30 days". One email each 7 days gives
emails on days 0, 7, …, 364: 53 in 365 days.

Effect: an owner who answers a complaint with the README number understates the
emails that a stranger can make.

Fix: "at most 5 in 30 days, 53 in a year".

### R4 — Low — the button keeps the stranger's name by default

Place: `examples/worker-starter/src/routes/newsletter_confirm.rs:104`–`107` (the field is
filled with the name of the newest subscribe); `crates/newsletter/README.md` risk 7.

Proof (run, local Worker): a subscribe with the name `<b>Call +1 555 0100</b>"><script>…`
gives a confirm page whose field has this text (escaped: `value="&lt;b&gt;Call +1 555
0100…"`, no script in the page). The `POST` of the button without a change writes it
(e2e "confirm page: the name field has the typed name"). README risk 7 names this.

Effect: a person who presses the button without reading keeps a text of 100 characters
that a stranger chose in each newsletter; the risk of M2 is now opt-out, not gone.

Fix: show the suggested name next to an empty field ("You typed: …") instead of as the
value, or leave the field empty when the subscribe came from another client than the
confirm (not known to the crate); at least say on the page that the name will be in
each newsletter (the hint does) and keep risk 7.

### R5 — Low — the consent version is the one of the `POST`, not of the page

Place: `examples/worker-starter/src/routes/newsletter_confirm.rs:24`, `:149`; the page
form has no version field.

Proof (reasoning): the confirm page is valid for 24 hours (`STAMP`), and the `POST`
writes the `CONSENT_VERSION` of the Worker that answers it. A deploy with a new
`CONSENT_TEXT` and version between the `GET` and the `POST` records the new version for
a person who saw the old text. Not run: it needs two builds.

Effect: the consent record can name a text that the person did not see, the thing that
the version is for.

Fix: put the version in the action URL or a field, and when it differs from the current
one, show the page again with the new text instead of confirming.

### R6 — Low — the e2e does not see where the confirmation email goes

Place: `examples/worker-starter/src/routes/newsletter.rs:151`; `scripts/e2e-newsletter.sh`.

Proof (run): mutation S1, `send_confirmation(ctx, subscription.mailbox().to_owned(),
token)`, passed `scripts/e2e.sh` with 255 of 255. Every address in the e2e that gets an
email is already its own mailbox.

Effect: a copy that sends to the mailbox sends `ana+news@example.com`'s email to
`ana@example.com`, which is another person at a provider without `+` addresses, and no
test fails.

Fix: one e2e subscribe of a new `+tag` address and a check that the email went to that
exact address and that the row's `address` is it.

### R7 — Low — at 200 % text size the heading of the confirm and unsubscribe pages goes past the edge

Place: `examples/worker-starter/src/pages.rs:37` (`h1` has no `overflow-wrap`).

Proof (run, Chromium, dark system theme, the root font size set to 200 % by a script
after the load; JavaScript on): at 320 pixels the form, confirm and unsubscribe pages
scroll sideways (`scrollWidth > clientWidth`); at 390 pixels the confirm and unsubscribe
pages do. The screenshots show "subscription" and "Unsubscribe" cut at the right edge.
At 100 % no page scrolls at 320, 390 or 1440 pixels, with or without JavaScript.

Effect: a person with large text must scroll sideways to read the title (WCAG 1.4.10).

Fix: `h1{overflow-wrap:anywhere}` (as `.big` has), or a heading size that shrinks on a
narrow window.

## Attacks that did not work

- **Who is on the list:** the same status and the same body for a new, a pending, a
  confirmed and a refused address (e2e digests); no timing difference (table above);
  no `CHECK` failure that gives 503 for one state only (walk); the email is sent after
  the answer also when the provider takes 3 s.
- **Confirm page:** a minimum stamp age of 0 s works and the default policy is killed by
  the e2e (mutation S2: "bad name: the page again, with the reason" fails); `Origin:
  null`, `Sec-Fetch-Site: same-site` and cross-site are `403`; a `POST` with only a
  same `Origin` and no `Sec-Fetch-Site` confirms (a browser without that header); a
  multipart body is `400`; extra fields `consent=forged-v9` and `source=evil` are
  ignored; `frame-ancestors 'none'`; HTML in the name is escaped; a second tab or a
  second `POST` says "already on the list"; the back button gets the read again
  (`no-store`); `Referrer-Policy: strict-origin` in the header and in `<meta>`, so the
  token is not in a `Referer`. 30 random tokens from one client: 30 times `410`, one D1
  read each, no write.
- **Unsubscribe:** the one-click `POST` works with a 20 MB body, no body, a chunked
  `text/plain` body, and a URL with upper-case hexadecimal and an extra field; the Worker
  does not read the body. `HEAD`, `OPTIONS`, `PUT`, `DELETE`, `PATCH` are `404` and change
  nothing. No limit stops a valid unsubscribe, also without the rate-limit bindings
  (e2e). Without a same-origin check the route can only unsubscribe the row of a valid
  signature.
- **Limits:** IPv4 and `::ffff:` of the same IPv4 share one count (6th is `429`); a
  list `203.0.113.60, 10.0.0.1` and a missing `CF-Connecting-IP` fall to the one shared
  key (6th is `429`); the client is counted before the network, and a refused client
  does not count the network. `check_network` with the client key instead of the network
  key is killed by a test.
- **Upgrade:** a database made by the three migrations of `v0.4.0` takes 0004; then a
  subscribe gives `200` and a pending row, and the cron (`/__scheduled`) deletes an old
  pending row, keeps the new one and logs no `prune:` error.
- **Mutations, 21, one at a time, each file restored with `git checkout`:** in
  `newsletter` the Gmail dots, the `+tag`, the `googlemail.com` map, the 7-day term,
  the first email after an unsubscribe, the confirm name, both terms of
  `CONFIRM_PAGE`, the first `unsubscribed_at`, the open-token term, the trim of the
  reader, `forget` by address, `as_hex`, the address and the name of the upsert, the
  empty local part, the decoding of the field name and the ASCII check of the header;
  in `rate-limit` the key of `check_network`; in the starter the stamp policy. All 19
  of the crates are killed by existing tests (not only by my probe); in the starter S2
  is killed and S1 survives (R6).
- **`rate-limit`:** `Key::Network` is a new variant of a public exhaustive enum; the
  CHANGELOG "Unreleased" says it and gives the upgrade line, so it needs a minor
  version (0.5.0). README, docs and the failure rule agree with the code.

## What I did not check

- A deployed Worker: remote D1, the timing on the network, the 30-second limit of R2,
  CPU time, the rate-limit bindings across Cloudflare locations.
- Real mail providers: whether `+tag` addresses bounce at a given provider, and the
  one-click `POST` of a real mail app.
- Firefox, Safari, a real screen reader, and the browser's own text-size setting (R7
  used a root font size of 200 %). The HTML has one `h1` per page, a label for each
  field, `role="status"` on the status text, and `aria-invalid` with
  `aria-describedby` on each refused field.
- The ZeptoMail and Gmail pages (L5) were not read again.
- `scripts/browser.sh`, `cargo test --workspace`, `cargo audit`, `cargo deny`.

## Verdict

| Crate | Verdict | Reason |
| --- | --- | --- |
| `newsletter` | **Release after fixes** | The nine findings are closed and 18 of 18 guard mutations are killed; the walk of 24 000 steps found no broken invariant. Fix the README of R1 (a daily limit) and R3. |
| `rate-limit` | **Release** | `check_network` and `Key::Network` match the README; the CHANGELOG has the upgrade line; the mutation is killed. |
| `forms` | **Release** | Not changed since review 24; the starter uses it as its README says. |
| `newsletter-sqlite` (example) | **Release** | Its tests kill every guard mutation, and its host agrees with a model on real SQLite. |
| `worker-starter` (example) | **Release after fixes** | Fix R1 before an app copies it; R2, R4 to R7 are Low. |
