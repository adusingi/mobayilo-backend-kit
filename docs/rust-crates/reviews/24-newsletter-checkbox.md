---
type: Review
title: "Review 24: newsletter, its SQLite example and the checkbox of forms"
description: Independent review of the new crate newsletter (subscribe upsert with send limits, confirm batch, signed unsubscribe links, RFC 8058 headers, the confirmation email), examples/newsletter-sqlite and the checkbox field of forms, with probes on SQLite and on local D1, 32 guard mutations and a verdict per crate.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-23T11:21:48+09:00" }
---

# Review 24: newsletter, its SQLite example and the checkbox of forms

Branch `docs/review-22-23` at `92d8ff7`. Scope: the new crate `crates/newsletter`,
`examples/newsletter-sqlite`, and the checkbox field of `crates/forms`. The newsletter
page of the starter and `site/` are out of scope. I read
[ticket 22](../tickets/22-forms-checkbox.md) and [ticket 23](../tickets/23-newsletter.md),
then `git diff v0.4.0...HEAD -- crates examples .github`, then the code as it is now. I
wrote none of this code.

Method: a throwaway probe file in `examples/newsletter-sqlite/src/tests/` (run with
`--nocapture`, then removed); a throwaway JavaScript Worker under `wrangler dev`
(wrangler 4.176.2, the version of the starter) that ran the **exact statements and bound
values** that the crate made (subscribe, confirm batch, unsubscribe, forget, page,
count, prune) on **local D1**, and read `meta.rows_read`, `meta.rows_written`,
`EXPLAIN QUERY PLAN` and `sqlite_sequence` after each step; a script that applied 32
mutations one at a time and restored each file with `git checkout`. "Run" means that a
command gave the output quoted. "Reasoning" means that I did not run it. Toolchain:
rustc 1.99.1. Servers only on ports 8797 and 9237; stopped at the end. Mailpit was not
needed. Outside reads: RFC 8058, RFC 2369, the ZeptoMail terms and the Gmail sender page.

## Gates

| Command | Result |
| --- | --- |
| `cargo test -p newsletter -p newsletter-sqlite -p forms --locked` | Pass, 0 failed |
| `cargo clippy -p newsletter -p newsletter-sqlite -p forms --all-targets --locked -- -D warnings` | Pass |
| `cargo clippy --lib --target wasm32-unknown-unknown -p newsletter -p forms -- -D warnings` | Pass |
| `cargo fmt --check -p newsletter -p newsletter-sqlite -p forms` | Pass |

I did not run `cargo test --workspace`, `cargo audit`, `cargo deny` or the starter scripts.

## Verdict

| Crate | Verdict | Reason |
| --- | --- | --- |
| `newsletter` | **Release after fixes** | The guards hold (32 of 32 mutations killed, the upsert and the batch are correct on local D1, the MACs are bound and compared in constant time). Fix M1 (aliases of one inbox bypass the send limit, and the README promises that nobody can fill an inbox), M2 (a stranger writes the name, consent and source that a confirmed row keeps), M3 (the README flow tells a stranger by timing whether an address is confirmed) and M4 (an unsubscribed person can get 3 emails a day without end, and the README says "one"), and the README text of L1 to L5. |
| `forms` | **Release** | The checkbox holds: every value and form of a body that I sent was read as the ticket says, a new page is never checked, and each of its 7 guards that I mutated is killed by a test. |
| `newsletter-sqlite` (example) | **Release** | The races, the limits and the plans are tested on real SQLite; add tests for M1, M2 and M4 when they are fixed. |

## Findings

### M1 — Medium — aliases of one inbox bypass the send limit

Place: `crates/newsletter/src/subscription.rs:92` (`check_address` keys the row by the
lowercase address as typed); `crates/newsletter/src/sql/schema.rs:47`
(`UNIQUE (list, address)`); `crates/newsletter/README.md:48`–`50` ("Nobody can fill
another person's inbox").

Proof (run, probe on real SQLite, one list, all at the same second `NOW`):

```text
sign_up for ana@gmail.com, a.na@gmail.com, an.a@gmail.com, ana+1@gmail.com,
ana+2@gmail.com, a.n.a+x@gmail.com, ana@googlemail.com
P1 confirmation emails at the same second to one Gmail inbox: 7
```

`mail-delivery` accepts `+` and any dot placement, so each form is a new row with its
own limit of 3 a day. Upper case is folded and Unicode domains are refused (ASCII only),
so those forms do not add rows.

Effect: a stranger can send any number of confirmation emails to one Gmail (or any
`+tag`) inbox, bounded only by the request limit of the host, while the README promises
the opposite.

Fix: keep the send times in a row keyed by a canonical mailbox (drop `+tag`; for
`gmail.com`/`googlemail.com` drop the dots and map to one domain), or at least by
domain plus local part without `+tag`; or change the README promise and name this risk
next to risk 2.

### M2 — Medium — a stranger writes the name, consent and source that the confirmed row keeps

Place: `crates/newsletter/src/sql/subscribe.rs:28`–`32` (`DO UPDATE SET ... name =
excluded.name, consent = excluded.consent, source = excluded.source, token_digest =
excluded.token_digest`).

Proof (run, probe on real SQLite):

```text
NOW       Ana subscribes ana@example.com, name "Ana", consent "2026-12-v1", source "footer"
NOW+600   a stranger subscribes the same address, name
          "Your account is locked, call +1 555 0100", consent "stranger-v9", source "stranger"
P2 first link: LinkDoesNotWork
P2 second link: Confirmed
P2 row after confirm: ("confirmed", "Your account is locked, call +1 555 0100", "stranger-v9", "stranger")
```

The person's own link stops working; the next email looks the same (it shows no name
and no consent text), so the person confirms it and the row records the stranger's
values. `sql::confirmed_page` gives this name to the newsletter service, which puts it
in a greeting. Consent and source come from the app, but a host that takes them from
the form (a hidden field) lets the stranger choose them too, and in every case the
recorded consent version is the one of the form that the stranger saw, not of a text
that the person saw. The confirmation email does not say what the person agrees to.

Effect: a stranger can put a text of 100 characters (for example a phishing sentence)
into each newsletter that a person gets, and the consent record of that person says
what the stranger saw.

Fix: do not take the name from a repeat on a pending row (keep the first name, or set
it to `NULL` when a repeat differs), or ask for the name only on the confirm page; say
in the README that consent and source must be constants of the app; and give the email
a place for one sentence of the consent text (a `Texts` field).

### M3 — Medium — the response time tells a stranger whether an address is confirmed

Place: `crates/newsletter/README.md:96`–`109` (step 4: `SendConfirmation` sends the
email, then the page shows `SUBSCRIBE_ANSWER`); `crates/newsletter/src/lib.rs:89`
(`SUBSCRIBE_ANSWER`).

Proof (reasoning from the code; the time was not measured): a host that follows step 4
calls the mail API (one HTTPS request to ZeptoMail) before it answers when the row is
new, pending or unsubscribed, and answers at once when the address is confirmed or a
repeat was refused. A stranger posts the address once: a slow answer means "not
confirmed". If it is fast, the stranger tries again after 10 minutes; a confirmed
address is fast every time, at any hour. The text is the same, but the timing is not.
RFC 8058 and the ticket ask that "every answer, error, time difference and side effect"
hides who is on the list.

Effect: a stranger learns in one or a few requests whether a known address is a
confirmed subscriber of a list.

Fix: in the README (and the starter), send the email after the answer
(`ctx.wait_until` on a Worker), so every subscribe answers after the same work; say
this next to `SUBSCRIBE_ANSWER`.

### M4 — Medium — an unsubscribed person can get 3 confirmation emails a day without end, and the record of the unsubscribe can be deleted

Place: `crates/newsletter/src/sql/subscribe.rs:33`–`34` (an `unsubscribed` row has the
same limits as a new one); `crates/newsletter/src/sql/care.rs:33`–`34` (the prune deletes
the row once it is `pending`); `crates/newsletter/README.md:202`–`203` (risk 6: "The
person gets one confirmation email").

Proof (run, probe on real SQLite): Ana confirms and unsubscribes; a stranger then posts
her address 5 times a day, 10 minutes apart, for 30 days.

```text
P3 confirmation emails to an unsubscribed person in 30 days: 90
P3 row: ("pending", Some(1766000002))
P3 prune 31 days after the last email: deleted 1; rows left 0
```

Effect: a person who said "no" gets about 90 emails a month from the sender's domain (a
reason to report it as spam), and once the stranger stops, the prune deletes the only
record of the unsubscribe.

Fix: a stricter limit after an unsubscribe (for example one confirmation email in 30
days), keep `unsubscribed_at` out of the prune (or keep the state `unsubscribed` until
a confirm), and correct risk 6.

### L1 — Low — an old unsubscribe link after a forget says "unsubscribed" and changes nothing

Place: `crates/newsletter/src/sql/unsubscribe.rs:9`–`10` ("A row that no longer exists
(a forget) changes nothing. Both are a success").

Proof (run, probe): Ana confirms (id 1), is forgotten, subscribes again and confirms
(id 2), then uses the link of an old email:

```text
P4 old link read ok: true, rows changed 0, state now "confirmed"
```

The host shows "You are unsubscribed", and she still gets the newsletter. The same
happens after the prune of M4 deletes her row.

Effect: a person who uses the link of an old email is told that it worked, keeps getting
the newsletter, and reports it as spam.

Fix: give the host the number of changed rows in the decision; for 0 rows of an id that
does not exist, show "This link is from an older subscription. Use the link in your
newest email." (the link holder already has the address, so this tells a stranger
nothing new).

### L2 — Low — the unsubscribe link reader refuses forms that a mail service can make

Place: `crates/newsletter/src/link.rs:51`–`63` (`token_field`, no percent-decoding),
`:212` (`digit`, lowercase only).

Proof (run, `UnsubscribeLink::read` on the query of a valid link of id 42):

```text
as sent                          -> works
tracking field after / before    -> works
leading ?                        -> works
upper-case hex                   -> InvalidLink
dot percent-encoded (%2E)        -> InvalidLink
first hex digit percent-encoded  -> InvalidLink
name percent-encoded (%74=)      -> InvalidLink
trailing %20 / trailing %0A      -> InvalidLink
semicolon separator (;x=1)       -> InvalidLink
```

Unproven: I did not find a named mail service that makes one of these changes. One
canonical text per token is good for the MAC, but the MAC is over the id and the bytes,
so decoding first loses nothing.

Effect: if a link rewriter or a copy and paste changes the link, the person gets "This
link does not work" and cannot unsubscribe.

Fix: percent-decode the value, accept upper-case hex, trim white space, then parse as
now.

### L3 — Low — a refused subscribe writes a row on D1 and uses an id

Place: `crates/newsletter/src/sql/subscribe.rs:25`–`35` with `AUTOINCREMENT` at
`crates/newsletter/src/sql/schema.rs:29`; `crates/newsletter/README.md:49` ("A refused
repeat changes nothing"), `:213`–`216` (rows read).

Proof (run, local D1, exact statements and values):

| Step | rows returned | `rows_read` | `rows_written` | `sqlite_sequence` after |
| --- | --- | --- | --- | --- |
| subscribe ana, new | 1 | 3 | 7 | 1 |
| subscribe ana, refused repeat | 0 | 4 | **1** | **2** |
| subscribe ana, refused repeat | 0 | 4 | **1** | **3** |
| subscribe ana, confirmed | 0 | 4 | **1** | **4** |
| subscribe bob, new | 1 (`id` 5) | 3 | 7 | 5 |

On SQLite (run): one insert, 5 refused repeats, one insert give Bob id 7. The table is
unchanged (`total_changes` does not count `sqlite_sequence`), but D1 bills the write.

Effect: each refused subscribe costs one D1 row written (100 000 a day on the Workers
Free plan), and the id in each unsubscribe link counts subscribe requests, so a
subscriber learns the traffic of the form. The README numbers of rows read (1) are not
the D1 numbers (3 and 4).

Fix: say this in the README (rows written per path on D1, ids are not dense); or make
the id with no upsert gap (for example a separate insert that runs only when no row
exists).

### L4 — Low — `unsubscribe_headers` accepts a URL that cannot be a valid header line

Place: `crates/newsletter/src/link.rs:162`–`175` (`MAX_URL_BYTES` 2048; userinfo and
fragment not refused); `:141`–`150` (`unsubscribe_url` adds about 70 bytes to a page URL
of up to 2048 bytes).

Proof (run):

```text
P6 page 2020 B: unsubscribe_url ok true
P6 url 2094 B: unsubscribe_headers ok false
P6 header line 'List-Unsubscribe: {value}' = 1114 chars (RFC 5322 line max 998)
P6 unsubscribe_headers(https://u:p@example.com/x?t=1) ok true
P6 unsubscribe_headers(https://example.com/x?t=1#frag) ok true
```

RFC 2369 section 2: "MTAs MUST NOT insert whitespace within the brackets", so a value
longer than one line cannot be folded, and RFC 5322 limits a line to 998 characters.

Effect: with a long page URL, the crate makes a link that its own header function
refuses, or a header that a mail system can break or drop; then the one-click button
is gone.

Fix: limit the page URL so that `unsubscribe_url` always fits in one header line (for
example 800 bytes), and refuse userinfo and a fragment in `unsubscribe_headers`.

### L5 — Low — the quotes are correct, but each leaves out a sentence that matters

Place: `crates/newsletter/README.md:27`–`35`, `:165`.

Proof (run, the pages read on 2026-12-23): the ZeptoMail quote is exact. The same terms
also say "You may only use the Email Channel to send transactional email
communications", "communications that facilitate an already agreed-upon transaction",
with "welcome emails" as an example; the README says only that the terms "do not name
this kind of email". The Gmail page says "email senders who send more than 5,000
messages per day **to Gmail accounts**" and "Marketing messages and subscribed messages
must support one-click unsubscribe"; the README leaves out "to Gmail accounts".

Effect: an owner who reads only the README does not see the rule that decides the
question to Zoho, and can count all sent emails instead of the emails to Gmail.

Fix: quote the transactional rule next to the advice to ask Zoho, and add "to Gmail
accounts".

## Attacks that did not work

- **Old confirmation links** after an unsubscribe, a forget, a new subscribe and a
  prune: each gives `LinkDoesNotWork` (existing tests, and probe P2). A second use is
  `AlreadyConfirmed`, also after 40 days.
- **A `GET`** of either page: `Error::NotPost`, no statement (mutation M12 killed).
- **A confirmed address** that a stranger subscribes again: no change, also not the name.
- **Two subscribes at the same time**: one email (existing race tests on two
  connections).
- **The upsert on D1**: `RETURNING` gives no row when `DO UPDATE ... WHERE` is false;
  the confirm batch gives `[1, 1]` then `[0, 1]`; a repeated unsubscribe writes 0 rows;
  `AUTOINCREMENT` gives a new id after a forget (5, then 6 after Bob was deleted).
- **Query plans on local D1, bound values, no `ANALYZE`**: unsubscribe
  `INTEGER PRIMARY KEY (rowid=?)`; forget `INDEX newsletter_subscribers_address`;
  page `INDEX newsletter_subscribers_state (list=? AND state=? AND rowid>?)`; count
  `COVERING INDEX newsletter_subscribers_state (list=?)`; prune
  `INDEX newsletter_subscribers_pending (token_at<?)`.
- **The send window**: the shift `sent_at_3 = sent_at_2, sent_at_2 = sent_at_1` uses the
  old values (SQLite semantics), so "3 in any 24 hours" is exact; a clock that goes back
  only refuses more.
- **A forget or a prune that resets the limit for a stranger**: forget is an admin
  action (README risk 3); the prune deletes only rows whose newest email is older than
  30 days, longer than the 24-hour window.
- **Cryptography**: HKDF salts differ (`newsletter.v1`, `forms.v1`,
  `passwordless-auth.v1`); both MACs have a domain label and a length-prefixed list
  name; the unsubscribe MAC is compared with `subtle`; the id must be canonical decimal
  and the MAC 64 lowercase hex, so one token has one text; a second `t` is refused. The
  table holds only keyed digests: without the key, it gives no working link.
- **The email**: brand and texts pass `is_display_text` (no line break), all HTML is
  escaped (mutation M24 killed), the page URL must be on the origin (M22 killed). The
  email does not show the visitor's name.
- **The headers**: `List-Unsubscribe-Post: List-Unsubscribe=One-Click`, one HTTPS URI in
  brackets, commas and brackets refused; the README says no redirect and DKIM over both
  headers, as RFC 8058 sections 3.1 and 4 ask.
- **The checkbox**: missing is "no"; `yes` is "yes"; `box=`, `YES`, `yes ` and any other
  value are `CheckboxValue` (existing tests, run). Probe (run, a required box):
  `updates=y%65s`, `upd%61tes=yes` and `updates=%79%65%73` are "checked";
  `updates=yes&upd%61tes=yes` and `updates=yes&updates` are `Malformed`;
  `updates=yes%00` and a bare `updates` are `CheckboxValue`; `UPDATES=yes` is
  `Unchecked`. A box twice refuses the body; a required missing box is
  `Unchecked` ("Check this box to continue."); a new page is never checked; a refused
  form shows the box checked only when the person sent `yes`; the HTML is
  `<input type="checkbox" id … aria-describedby … aria-invalid>` then `<label for>`;
  `checked()` is `false` for a field that is not a box. `Entry::set(box, "yes")` can
  check a box, and its doc says not to. The exhaustive `Kind` and `Problem` are a
  decision with a reason in the CHANGELOG.

## Mutations

32 guards, each removed alone, then restored with `git checkout`; the tree was clean
after each. Every one was killed by a failing test (not by a compile error; I checked
the failing test names of 10 of them).

| Id | Guard removed | Result |
| --- | --- | --- |
| M1–M5 | subscribe: confirmed guard, 10-minute guard, 24-hour guard, shift of `sent_at_3`, `decide` sends on 0 rows | killed |
| M6–M9 | confirm: `state = 'pending'`, validity, list, `FIND_CONFIRMED` state | killed |
| M10–M11 | unsubscribe: clear the token, list | killed |
| M12–M15 | `check_post`, MAC compare, list in the unsubscribe MAC, list in the confirm digest | killed |
| M16–M17 | repeated `t`, leading zero in the id | killed |
| M18–M20 | `AUTOINCREMENT`, prune of pending only, prune age 30 days | killed |
| M21–M25 | page URL without query, page on the origin, `check_time`, HTML escape of `<`, comma and brackets in the header | killed |
| M26–M32 | forms: other box value, required box, checked only for `yes`, `checked()` kind, box `autocomplete`, box before label, empty box value | killed |

## What I did not check

- A mail scanner that runs pages and presses buttons (it would confirm or unsubscribe):
  no scanner was available; unproven.
- What real mail clients and link rewriters do to the links (L2) and to the HTML of the
  email (Gmail, Outlook, Apple Mail); no client was used.
- The time difference of M3 on a deployed Worker; not measured.
- Remote D1, the Workers Free plan limits as billed, and the CPU time on a Worker.
- The checkbox with a screen reader or a real click on the label.
- `cargo test --workspace`, `cargo audit`, `cargo deny`, the starter (out of scope).
