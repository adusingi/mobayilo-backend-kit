---
type: Guide
title: "worker-starter"
description: A copy-ready Cloudflare Worker in Rust with sign-in by email (6-digit code and link) on D1, a session, one protected page, sign-out, a contact form with spam protection, a newsletter list (subscribe with a confirmation email, unsubscribe with one click), and mail through ZeptoMail or a local Mailpit; with the commands to run it, its end-to-end test and its measurements.
tags: [rust, cloudflare-workers, d1, auth, mail, newsletter, example]
---

# worker-starter

Maintained by adusingi. AI tools wrote much of the code.

A Cloudflare Worker in Rust that uses the crates of this repository together. It is the
integration test of the crates and the start for a new product: copy this folder.

- The connections to D1, to the rate-limit bindings and to the mail provider come from
  [`worker-host`](../../crates/worker-host/README.md); this folder has no adapter of its own.
- Sign-in by email with a 6-digit code and a link (`passwordless-auth`), the email text
  (`passwordless-email`), mail over HTTP (`mail-delivery`): ZeptoMail in production,
  Mailpit in development. The client of the send limits is the `ClientKey` of
  `rate-limit` (`client:<address>`, new in 0.2.0: after an update from 0.1.0, the send
  limit of each client starts again from zero once, as the rows of the current window
  have the old key). Its network is the `NetworkKey` (the IPv6 /48, or the IPv4
  address), for the daily network limit of 0.3.0. When no provider is configured,
  sign-in is refused and nothing is stored. A reached send limit gives the neutral
  "check your email" answer; a failed limiter (`SendRefusal::LimiterUnavailable`, for
  example a database without migration 0002) gives a 503 page and one log line without
  values.
- D1 for storage. Migration 0001 is the crate's `sql::SCHEMA` of 0.2.0 (never edited);
  migration 0002 is `sql::MIGRATION_0_3`. The build fails when 0002 and the crate
  differ.
- A session cookie `__Host-session`, the protected page `/account`, sign-out and sign-out
  everywhere (CSRF state in the form, same-origin check on every `POST`).
- A contact page `/contact` (`forms`) with every layer of the crate except Turnstile:
  one definition for the checks and the HTML, the same-origin check, a minute limit of
  `rate-limit` before the body is read (5 posts per client in 60 seconds, binding
  `RATE_LIMIT_CONTACT`; a counter failure closes the form with 503), the trap field,
  the signed stamp (3 seconds to 24 hours), at most 2 links, and one send per stamp
  with the daily limits (10 for one client, 30 for one network, 200 in all) in one D1
  batch before the send. A filled trap or a bad stamp shows the values again. The
  message goes to `CONTACT_INBOX` with the visitor's address as reply-to; the visitor's
  text comes last, after a separator line, and the build fails when the longest values
  cannot fit in one message of `mail-delivery`. Each page says what happened, and
  "sent" only after the provider accepted the message. Migration 0003 is
  `forms::sql::SCHEMA`; the build fails when they differ. The form works without
  JavaScript. Read the risks in the `forms` README: about 20 IPv4 addresses close the
  form for everyone for 24 hours.
- A newsletter list (`newsletter`, one list `news`). The page `/newsletter` is a form of
  `forms`: an optional name, the email address and a consent box that is never checked
  on a new page. Before the body is read, two minute limits of `rate-limit`: 5
  subscribes per client (`check_client`) and 20 per network (`check_network`: the IPv6
  /48, or the IPv4 address) in 60 seconds, bindings `RATE_LIMIT_NEWSLETTER` and
  `RATE_LIMIT_NEWSLETTER_NETWORK`; a counter failure closes the form with 503. Then the
  stamp and the trap of `forms`; after every check of the input, the daily limits of
  `forms::sql::record` in one D1 batch (one send per stamp; 20 for one client, because a
  classroom or an office shares one IPv4 address; 40 for one network; 200 in all, which
  bounds the emails of one day; an app that expects more sets higher numbers): a stamp
  sent twice gets 409, a limit 429, a storage failure 503, each with the form again.
  The record never sees the address, so its answer is the same for every address. Then
  the subscribe: one guarded D1 statement, keyed by the
  inbox (`ana+news@example.com` and `ana@example.com` are one row), with at most one
  confirmation email for one inbox in 10 minutes and 3 in 24 hours. The page then shows
  the same text in every case but a storage failure ("If this address is not on the
  list yet, we sent a link to confirm it."), and the email is built and sent **after**
  the answer (`ctx.wait_until`), so neither the text nor the time of the answer tells
  who is on the list. A failed email is one log line without the address and the token.
  Every send of the starter (sign-in, contact, newsletter) stops after 10 seconds for the
  request and the answer body together (`AbortSignal`), with a log line; the sign-in and
  the contact page then say that the send is not confirmed.
- The link of the email opens `/newsletter/confirm`. Its `GET` reads the row once and
  changes nothing (mail scanners open links). It shows the consent sentence (the same
  sentence as the box), a name field filled with the name of the subscribe, and a
  button; only the `POST` of the button writes the name and the consent version, so a
  stranger who typed the address decides neither. The name field is a second small form
  of `forms` (same origin, trap, a stamp with a minimum age of 0 seconds, and a hidden
  field with the version of the consent sentence); its action holds the token that was
  read and nothing else of the URL. When the hidden version is missing or not the
  current one, nothing is written, and the page comes again with the current sentence. The link of each newsletter
  email opens `/newsletter/unsubscribe`: a page with one button; its `POST` (one D1
  batch) also takes the one-click `POST` of a mail app (RFC 8058) with `200` and no
  redirect, and it has no same-origin check and no request limit (the signed link alone
  says who unsubscribes). An unsubscribed person stays unsubscribed after a new
  subscribe until they confirm again. Migration 0004 is `newsletter::sql::SCHEMA`; the
  build fails when they differ. The cron trigger deletes pending rows after 30 days.
  The starter does not send the newsletter: see "Send the newsletter" below.
- Server-rendered HTML, no JavaScript framework. The only script is the one that enables
  the button of the link confirm page. Every answer has `Referrer-Policy: strict-origin`
  (header and `<meta>`), also the pages of the two newsletter links: it sends only the
  origin, never the token of their URL. With `no-referrer` a browser sends
  `Origin: null` on a form `POST`, and the same-origin check refuses every form. The
  pages of the newsletter links also have `X-Robots-Tag: noindex`.

## Files

| File | What it does |
| --- | --- |
| `src/lib.rs` | The `fetch` and `scheduled` entry points. |
| `src/config.rs` | Reads and checks every setting; selects the mail provider. |
| `src/routes/` | One file per step: `issue.rs` (send the email), `code.rs`, `link.rs` (confirm page and its `POST`), `session.rs` (redeem, protected page, sign-out). |
| `src/routes/contact.rs` | The contact form: its definition, the order of the layers, the pages. |
| `src/routes/contact_mail.rs` | The email of a contact send, and the build-time check of its size. |
| `src/routes/newsletter.rs` | The newsletter form: its definition, the limits, the subscribe. |
| `src/routes/newsletter_mail.rs` | The confirmation email, built and sent after the answer (`wait_until`). |
| `src/routes/newsletter_confirm.rs` | The confirm page, its name form, the consent sentence and its version, and its `POST`. |
| `src/routes/newsletter_unsubscribe.rs` | The unsubscribe page and its `POST` (also the one-click `POST`). |
| `src/limits.rs` | The minute limits of the two forms. |
| `src/store.rs` | The rows of the statements of `passwordless_auth::sql`, and the check of their migration. |
| `src/form_store.rs` | The record of one send of `forms::sql` (the contact form and the daily limits of the newsletter form). |
| `src/newsletter_store.rs` | Runs the statements of `newsletter::sql` and gives their decisions. |
| `src/mail.rs` | Renders the email and sends it. |
| `src/http.rs`, `src/pages.rs`, `src/newsletter_pages.rs` | Request helpers, security headers, HTML. |
| `migrations/0001_passwordless_auth.sql` | `sql::SCHEMA` of 0.2.0 as a D1 migration. |
| `migrations/0002_passwordless_auth_0_3.sql` | `sql::MIGRATION_0_3`: the network column of the send log. |
| `migrations/0003_form_sends.sql` | `forms::sql::SCHEMA`: the sends of the contact form. |
| `migrations/0004_newsletter.sql` | `newsletter::sql::SCHEMA`: the subscribers of the newsletter. |
| `scripts/serve.sh` | Starts Mailpit and `wrangler dev` for the two tests below. |
| `scripts/e2e.sh` | The end-to-end test (curl), with `e2e-lib.sh` (helpers), `e2e-contact.sh`, and for the newsletter `e2e-newsletter-lib.sh`, `e2e-newsletter.sh`, `e2e-newsletter-links.sh`, `e2e-newsletter-fail.sh`, `e2e-newsletter-slow.sh` and `slow-mail.py` (a slow mail provider). |
| `scripts/browser.sh`, `scripts/browser.mjs`, `scripts/browser-newsletter.mjs`, `scripts/browser-layout.mjs` | The browser test (Chromium, Playwright), with the layout checks and screenshots at 320, 390 and 1440 pixels, at 100 % and 200 % text size. |

## Run it locally

You need Rust (the toolchain of `rust-toolchain.toml` and the `wasm32-unknown-unknown`
target), `cargo install worker-build@^0.9`, Node.js 22 or later and
[Mailpit](https://mailpit.axllent.org). No Cloudflare account is needed.

```sh
cd examples/worker-starter
npm install                                   # wrangler, pinned in package.json
cp .dev.vars.example .dev.vars                # then set AUTH_MASTER_KEY:
openssl rand -hex 32                          # paste the output into .dev.vars
mailpit                                       # in a second terminal; UI on http://127.0.0.1:8025
npx wrangler d1 migrations apply DB --local   # creates the local D1 tables
npx wrangler dev --local-protocol https       # builds with worker-build, serves https://localhost:8787
```

Open `https://localhost:8787` and accept the local certificate. The sign-in email
arrives in Mailpit, and so do the messages of `https://localhost:8787/contact` (to
`CONTACT_INBOX` of `wrangler.jsonc`). `https` is necessary: the `__Host-` cookies need `Secure`, and
`passwordless-email` accepts only an `https` link.

`wrangler dev` prints one line per request without the query string. Do not add
logging of the query or of form bodies: the link token is in them.

## End-to-end test

```sh
bash scripts/e2e.sh
```

The script starts its own Mailpit (port 18025, SMTP 18026) and `wrangler dev` (port
8790, inspector 9229) with a fresh
local D1 and a throwaway key under `.wrangler/e2e` (git-ignored); it does not read your
`.dev.vars`. It drives the Worker with `curl` (one cookie jar per browser) and checks:
the code flow (also a code from another browser and a used code), the link flow opened in
another browser (also a cross-site `POST` and a `POST` without the nonce cookie, and a used
link), five wrong codes followed by the right one, sign-out (also a wrong CSRF value), sign-out
everywhere (other devices and an open code stop working), the link-only email (the fourth
email to one address in a day has no code, and its text and HTML never name a code), the
sender name (`EMAIL_FROM_NAME`), the cron handler, and a Worker without a mail provider
(sign-in refused with 503, no cookie), and `Referrer-Policy: strict-origin` on error
pages, and a database without migration 0002 (the send limit fails: 503, no cookie,
and one log line `send limit: storage failed` without the address). The contact form:
the page (labels, the hidden trap, no script), a send faster than 3 seconds (422, the
values stay, nothing sent), a send (the mail in Mailpit, its subject and reply-to), a
second send of one stamp (409, nothing sent), a cross-site `POST`, a
filled trap (400, the values again with a new stamp and an empty trap, "not sent"; the
send from that page arrives once), a changed stamp (the values stay), a wrong address
(the focus on that field), three links, a field that comes twice, the minute limit of
one client (the 6th post in a minute gets 429, the text, `Retry-After: 60`, nothing
sent), the daily limit of one client (the 11th send gets 429 with a text that is true
for each limit), the order of the email (the message last, after the separator), a
Worker without the rate-limit binding (503 "not sent", one log line), and a database
without migration 0003 (503 "not sent", one log line). Each contact check has its own
client address, except the limit checks. The limit checks wait twice for a new minute,
so the test takes about two minutes longer.

The newsletter, on local D1 and Mailpit: the form (the box first and never checked, a
missing box, a name that an email cannot show, a cross-site `POST`); a subscribe; the
same subscribe again and by an alias (`+tag`), one email only; a new `+tag` address
gets its email at exactly that address, and the row keeps it; each subscribe has its own
stamp, and the same stamp twice gets 409 (one row, one email); the same status and the
same body for a new, a pending, a confirmed and an unsubscribed address; the email has
only the confirm link. The confirm page: its `GET` asks, shows the typed name and
changes no row; a link with tracking fields gives a form action with the token only; a
cross-site `POST` and `Origin: null` are refused; a bad name shows the page again with
the value and a new stamp; a `POST` with an old or a missing version of the consent
sentence gets 409, the current sentence, the typed name and a new stamp, and changes no
row; the `POST` at once with a changed name writes the name and the consent version; the second `POST` and the `GET` after the confirm say "already on the
list"; a changed and a cut token. The unsubscribe: the `GET` changes nothing, a changed
signature, the button, and the one-click `POST` from another origin without cookies as
`multipart/form-data` and as urlencoded, 8 times in a row from one address (no request
limit). An old confirmation link after an unsubscribe; an unsubscribed person stays
`unsubscribed` after a new subscribe (no email within 10 minutes of the last one; then
one email) until the confirm; the link of a deleted row. The minute limits per client
and per network (`Retry-After: 60`, nothing stored); the daily limits (the 21st
subscribe of one client and the 201st of the form get 429 and store nothing: the test
writes the earlier sends into D1 and does not wait; a failed record batch gets 503,
stores nothing and sends no email); a failed email (the same answer, a
log line without the address and the token); a storage failure on each route (the table
is renamed under the running Worker: 503, never "sent"); the prune of the cron (an old
pending row goes, confirmed and unsubscribed rows stay); a mail provider that answers
after 3 seconds (`scripts/slow-mail.py` in front of Mailpit: the answer comes in less
than 1.5 s, and the email still arrives) and after 12 seconds (the answer still comes at
once; the send is stopped after 10 s with its log line; the sign-in and the contact page
say that the send is not confirmed); no mail provider, no rate-limit binding (a
valid unsubscribe still works), no table. The email goes out after the answer, so the
test polls Mailpit (at most 15 s) and never sleeps a fixed time for it. A check that no
email came first subscribes a new address and waits until its email has arrived, then
1 s more: the email of each earlier request was sent before it.

Result on 2027-01-01: **293 of 293 checks passed**, with Mailpit v1.31.4
over its HTTP API (not a stub). Other ports: `E2E_PORT`, `E2E_INSPECTOR_PORT`,
`E2E_MAILPIT_PORT`, `E2E_SMTP_PORT`, `E2E_SLOW_MAIL_PORT` (see `scripts/serve.sh`). The script stops with a clear message when a
port is already in use or when Mailpit or the Worker ends before it answers. At the end
it waits (at most 15 s) until each process that it started has ended, so you can start
the browser test directly after it.

## Browser test

```sh
npx playwright install chromium   # once: the Chromium of the pinned Playwright
bash scripts/browser.sh
```

curl sends only the headers that a script gives it, so it cannot find a page header
that changes what a browser sends. This test drives a real Chromium: the code flow, the
link flow opened in a second browser profile (the button is enabled by a pointer move,
as a person does), a refused code, the status of each form `POST`, the `Origin` header
that Chromium sent, and `Referrer-Policy` on the pages. The contact form three times: with
JavaScript; with a trap that a script fills, as a password manager can (the form comes
back with the values, an empty trap and a new stamp; the second send arrives once); and
with JavaScript off and the keyboard only (Tab reaches each field once
and never the trap; a message with three links comes back with the focus on it and the
error tied to it; the corrected message is sent). The newsletter twice: with JavaScript
and the mouse (the browser asks for the box itself, a bad name comes back with the
values, the confirm page in a second profile with the typed name, a changed name, the
`POST` at once with the real `Origin`, the unsubscribe), and with JavaScript off and the
keyboard only (Tab order, Space on the box, the confirm page: the name field, then the
button). Each newsletter page, the contact page and the sign-in page are checked at 320,
390 and 1440 pixels, at 100 % and 200 % text size:
nothing is wider than the window, each field has a label, each element that Tab reaches
shows a focus ring; the screenshots are under `.wrangler/browser/screens`. It uses the
same start-up and ports as `e2e.sh`, under `.wrangler/browser`. CI runs it. Result on
2027-01-01: **241 of 241 checks passed** in Chromium 161
(Playwright 1.66.1). With `no-referrer` the email
form `POST` gets 403, because Chromium sends `Origin: null`.

## Send the newsletter

The starter keeps the list; it does not send the newsletter. **Do not send the newsletter
with ZeptoMail**: its terms forbid newsletters and marketing email (newsletter README).
Use a service that permits newsletters. For each confirmed person, your app gives that
service the address, the unsubscribe link and the two headers of one-click unsubscribe:

```rust
use newsletter::{sql, unsubscribe_headers};

// The confirmed people of the list, in pages by id (at most 1 000 rows a page);
// for the next page, give the last id of this page instead of 0.
let page = sql::confirmed_page("news", 0, 500)?; // columns: id, address, name
// For each row:
let page_url = format!("{}/newsletter/unsubscribe", config.origin);
let url = config.newsletter.unsubscribe_url("news", id, &page_url)?;
let headers = unsubscribe_headers(&url)?;
// List-Unsubscribe: headers.list_unsubscribe (`<https://…/newsletter/unsubscribe?t=…>`)
// List-Unsubscribe-Post: headers.list_unsubscribe_post (`List-Unsubscribe=One-Click`)
// Put `url` in the text of the email too, where people can see it.
```

The service must sign both headers with DKIM (RFC 8058, section 4). The link works for as
long as `AUTH_MASTER_KEY` stays the same; the page `/newsletter/unsubscribe` of this
Worker answers the button of a person and the one-click `POST` of a mail app.

## Deploy

1. `npx wrangler d1 create worker-starter`; put the id into `wrangler.jsonc`.
2. `npx wrangler d1 migrations apply DB --remote`. A Worker of an earlier version
   that is already deployed: apply the migrations **before** you deploy the new code
   (0002 is new in 0.3.0, 0003 in 0.4.0, 0004 in 0.5.0); the old Worker keeps
   working on the migrated database.
3. Set `APP_ID`, `APP_NAME`, `APP_ORIGIN`, `EMAIL_FROM` (a sender verified in
   ZeptoMail) and `CONTACT_INBOX` (where the contact form sends; without it the form
   sends nothing and says so) in `wrangler.jsonc`. `EMAIL_FROM_NAME` (optional) is the sender name that
   mail clients show.
4. `npx wrangler secret put AUTH_MASTER_KEY` and
   `npx wrangler secret put ZEPTOMAIL_SEND_MAIL_TOKEN`. Keep `AUTH_MASTER_KEY` the same:
   a new key breaks the unsubscribe links in the newsletter emails that people already
   have (newsletter README, "Risks you accept", 1).
5. The confirmation email of the newsletter goes through ZeptoMail. Its terms do not
   name this kind of email: ask Zoho before you turn the newsletter page on in
   production (newsletter README, "The crate does not send the newsletter").
6. `npx wrangler deploy`. Do not set `APP_DEPLOYMENT` or `MAILPIT_*` in production: the
   Worker is then production, and Mailpit is refused.
7. The minute limits of the contact form and of the newsletter form are the
   `ratelimits` bindings in `wrangler.jsonc` (Wrangler 4.36.0 or later); keep them, the
   forms need them. Put a rate limiting rule per
   IP (and per IPv6 /48) in front of `POST /sign-in`, `POST /contact` and
   `POST /newsletter` too
   (passwordless-auth README, risk 4): the binding is approximate and counts per
   Cloudflare location. Workers Logs stay off (`observability`), because a
   log of the full URL holds a working link.

In a copy outside this repository, replace the seven `path` dependencies in `Cargo.toml`
with `{ git = "https://github.com/adusingi/mobayilo-backend-kit", tag = "<tag>" }`.

## Measurements

Measured on 2026-12-22 on an Apple M5 laptop. These numbers are local; **a measurement
on a deployed Worker is still open**.

**Wasm size** (`worker-build --release`, worker-build 0.9.0 with its `wasm-opt`):

| Build | Raw | gzip -9 |
| --- | --- | --- |
| This Worker, `build/index_bg.wasm` | 678 316 B (662 KiB) | 245 097 B (239 KiB) |
| Upload that `wrangler deploy --dry-run` reports (Wasm and JavaScript) | 707.92 KiB | 253.51 KiB |
| Baseline: `worker` with D1 and `serde_json`, no crate of this repository | 212 729 B | 65 538 B |
| Baseline + `passwordless-auth` | 256 668 B (+44 KB) | 81 610 B (+16 KB) |
| Baseline + `mail-delivery` | 312 927 B (+100 KB) | 108 337 B (+43 KB) |
| Baseline + `passwordless-email` | 432 656 B (+220 KB) | 150 179 B (+85 KB) |
| Baseline + all three | 564 988 B (+352 KB) | 206 090 B (+141 KB) |

After ticket 18 (the link-only email of `passwordless-email`, reply-to and sender name in
`mail-delivery`), this Worker's `build/index_bg.wasm` is 682 180 B raw and 246 024 B gzip -9
(+3.9 KB and +0.9 KB; measured locally on 2026-12-22). The other rows are from before.

With the contact page (`forms`, ticket 21, with the fixes of review 21: the minute
limit, the D1 batch and the email module) `build/index_bg.wasm` is 753 210 B raw and
269 388 B gzip -9; the same build without it is 687 170 B and 247 763 B (+66.0 KB and
+21.6 KB; measured locally on 2026-12-23).

With the newsletter pages (`newsletter`, ticket 24, after the fixes of review 24)
`build/index_bg.wasm` is 833 889 B raw and 295 793 B gzip -9; the same toolchain builds
the starter before the newsletter (commit `92d8ff7`) to 755 079 B and 270 256 B
(+78.8 KB and +25.5 KB; measured locally on 2026-12-23). After the corrections of the
recheck of review 24 (the daily limits of the newsletter form, the time limit of each
send, the version field of the confirm page) it is 838 461 B raw and 297 738 B gzip -9
(+4.6 KB and +1.9 KB; measured locally on 2026-12-23).

With `worker-host` in the place of the adapters of this folder (ticket 28)
`build/index_bg.wasm` is 835 325 B raw and 295 094 B gzip -9; the same toolchain builds the
starter before it to 838 335 B and 297 728 B (measured locally on 2027-01-01).

The free plan accepts 3 MB after compression. Most of the size of `passwordless-email`
comes from its `url` dependency (IDNA and Unicode tables).

**CPU time.** `wrangler dev` does not report CPU time, and the Workers runtime freezes
the clock during a request, so a Worker cannot time itself. Two measurements instead:

1. *The crate work of each route*, without D1 and `fetch`: `examples/sign-in-bench`
   runs it 15 × 1 000 times. Natively (`cargo run --release -p sign-in-bench`) and as
   Wasm on V8, the engine of Workers (`cargo build --release -p sign-in-bench --target
   wasm32-wasip1`, then `node examples/sign-in-bench/run-wasm.mjs`, from the repository
   root). Median per call, warm:

   | Route (crate work) | Native | Wasm on V8 (Node.js 26) |
   | --- | --- | --- |
   | Key derivation (every request) | 3.9 µs | 2.3 µs |
   | `POST /sign-in` (issue, decision, email, mail request) | 11.0 µs | 12.5 µs |
   | `POST /sign-in/code` (reserve, compare, redeem batch) | 3.4 µs | 3.8 µs |
   | `GET /sign-in/link` (confirm page) | 1.5 µs | 1.6 µs |
   | `POST /sign-in/link` (parse, reserve, compare, redeem batch) | 4.3 µs | 4.9 µs |
   | `GET /account` (session statement) | 0.2 µs | 0.3 µs |

   So the crates use far less than 1 % of the 10 ms CPU limit of the free plan. Limits:
   warm code after many calls; the first request of a new isolate is slower; the
   `worker` crate, `serde-wasm-bindgen` and the JavaScript glue are not in it.
2. *Wall time of the whole request* under `wrangler dev`, as it prints it, during the
   end-to-end test: median 2–4 ms per route (`POST /sign-in` 4 ms, with the Mailpit
   `fetch`; the first request of the session 20 ms). This includes local D1 (SQLite) and
   the local proxy, so it is an upper bound of the CPU time on this machine, not a CPU
   time.
3. *Start-up*: `npx wrangler check startup` measured 3.8 ms of active CPU time for the
   start-up phase on this machine (Wasm compile and instantiation).
