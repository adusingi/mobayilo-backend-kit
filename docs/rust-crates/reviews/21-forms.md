---
type: Review
title: "Review 21: forms, its SQLite example and the contact page of the starter"
description: Independent review of the new crate forms (stamp, trap, links, HTML, Turnstile reading, the guarded SQL record and the prune), examples/forms-sqlite and the contact page of examples/worker-starter, with probes on SQLite and on local D1, 24 guard mutations and a verdict per crate.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-23T01:20:00+09:00" }
---

# Review 21: forms, its SQLite example and the contact page of the starter

Branch `docs/review-21` at `b76f983`. Scope: the new crate `crates/forms`,
`examples/forms-sqlite`, and the contact page of `examples/worker-starter` (route,
D1 adapter, migration 0003, cron prune, tests). The site is out of scope. I read
[ticket 21](../tickets/21-forms.md), then `git diff development...HEAD -- crates examples
.github`, then the code as it is now. I wrote none of this code.

Method: throwaway probe tests in `crates/forms/tests/` and in `examples/forms-sqlite`
(run with `--nocapture`, then removed); a throwaway JavaScript Worker under
`wrangler dev` (wrangler 4.176.2, the version of the starter) that ran `RECORD_SEND` on
**local D1 with bound values** and read `meta.rows_read` and `meta.rows_written`; the
starter end-to-end and browser tests; a script that applied 24 mutations one at a time
and restored each file with `git checkout`. "Run" means that a command gave the output
quoted. "Reasoning" means that I did not run it. Toolchain: rustc 1.99.1. Servers only on
ports 8796, 9236, 18030 and 11030; all stopped at the end. Turnstile was never called.

## Gates

| Command | Result |
| --- | --- |
| `cargo test -p forms -p forms-sqlite` | Pass, 0 failed |
| `cargo clippy -p forms -p forms-sqlite --all-targets --locked -- -D warnings` | Pass |
| `cargo clippy -p forms --lib --target wasm32-unknown-unknown -- -D warnings` | Pass |
| `cargo fmt --check -p forms -p forms-sqlite` | Pass |
| `bash scripts/e2e.sh` (starter) | **92 of 92** checks passed |
| `bash scripts/browser.sh` (starter, Chromium 161.0.8219.4) | **34 of 34** checks passed |

I did not run `cargo test --workspace`, `cargo audit`, `cargo deny` or actionlint.

## Verdict

| Crate | Verdict | Reason |
| --- | --- | --- |
| `forms` | **Release after fixes** | The stamp, the trap, the escaping, the same-origin rule and the guarded statement hold (every mutation of a guard but two killed, races pass). Fix M1 (a used or a refused stamp costs D1 rows without a bound), M3 (two refusals drop the text, and the README says that they keep it), M4 (a hidden value is not protected and its problem is not shown), and the README text of M2, L1 and L3. |
| `worker-starter` (example) | **Release after fixes** | The page is honest for most answers and works without JavaScript. Fix M1 (no minute limit, although the README of `forms` asks for one), M2 (the limit text names "your network" for every limit) and M3 (the text of a trap or a stamp refusal is lost). |
| `forms-sqlite` (example) | **Release** | The races, the limits and the plans are tested on real SQLite; add the tests of L1 and L4. |

## Findings

### M1 — Medium — one stamp can be posted without a bound, and each post costs D1 rows

Place: `crates/forms/src/sql/record.rs:25`–`33` (`RECORD_SEND`), `:32` (`DO UPDATE SET
replays = replays + 1`); `examples/worker-starter/src/routes/contact.rs:113` (the record
runs with no minute limit before it); `crates/forms/README.md:183` (the host "must" count
minute limits); "Risks you accept" names no cost of this.

Proof (run, local D1, a Worker that binds the eight values as the starter does). 200 rows
of the form in the window:

| Post | `rows` | `rows_read` | `rows_written` |
| --- | --- | --- | --- |
| A new, unused stamp from a new client at the form limit | `[]` (limit) | 204 | 0 |
| **The same unused stamp again** | `[]` (limit) | 205 | 0 |
| A replay of a used stamp (each one) | `[{"replays":n}]` | 4 | **1** |

On SQLite (run, `forms-sqlite` probe): 1 000 replays of one stamp give
`total_changes +1000, replays column 1000`; one unused stamp posted 3 times at the form
limit gives `[LimitReached, LimitReached, LimitReached], writes 0` — the stamp stays
unused, so it can be posted again for 24 hours. The plan is
`SEARCH form_sends USING COVERING INDEX form_sends_form (form=? AND sent_at>?)`: each
entry in the window is one row read.

Effect: on the Workers Free plan (5 million D1 rows read a day for the account), about
24 400 posts of **one** stamp from **one** address, after the form limit is full, use the
daily read limit, and then every D1 query of the account (sign-in too) fails until the
next day. That is about a quarter of the 100 000 requests that a plain flood needs. Each
replay also writes one row (100 000 a day on the Free plan). The starter has no minute
limit at all, so nothing slows one address down.

Fix: in the starter, a minute limit of `rate-limit` on `POST /contact` before `receive`
(as the README asks). In the crate, do not write on a replay and do not let a refused
stamp come back for free: for example `ON CONFLICT DO NOTHING` plus a one-row
`SELECT 1 … WHERE stamp_digest = ?` only when no row came back, or a cap
(`DO UPDATE SET replays = replays + 1 WHERE replays < 3`, then no row = "already sent"
when the stamp exists). Add to "Risks you accept" the rows read of one post at the
limit (about the form limit) and the Free plan numbers.

### M2 — Medium — about 20 addresses close the form for everyone for a day, and the starter then blames the visitor's network

Place: `crates/forms/src/sql/record.rs` (`DailyLimits::DEFAULT`, form limit 200);
`examples/worker-starter/src/routes/contact.rs:45` (`LIMIT`); `crates/forms/README.md:197`
(risk 3 speaks only of a shared network).

Proof (run): the existing test `ten_a_day_for_one_client_thirty_for_one_network_two_hundred_for_the_form`
shows that client 999 of network 999, which never sent, gets `LimitReached` after 200
sends of others. `NetworkKey` is the whole address for IPv4 and the /48 for IPv6
(`crates/rate-limit/src/key.rs:83`–`89`). So 20 IPv4 addresses × 10, or 7 IPv6 /48
networks × 30, fill the 200. `sql::decide` gives one `LimitReached` for all three limits,
and the starter shows "this site has received too many messages **from your network**
today" for each of them.

Effect: an attacker with 20 proxy addresses closes the contact form of a site for every
person for 24 hours (and puts 200 messages in its inbox), and each real visitor reads a
false reason. The README lists the shared network as a risk, not the closed form.

Fix: add the risk with its numbers to "Risks you accept". Change the starter text to a
reason that is true for each limit ("too many messages today"), or let the statement
tell which limit was reached. Consider a lower client limit before the form limit counts.

### M3 — Medium — a trap or a stamp refusal drops the message, and the README says that it keeps it

Place: `crates/forms/src/receive.rs:26`, `:29`, `:144` (`Trap` and `BadStamp` carry no
`Entry`, although the fields were already read); `examples/worker-starter/src/routes/contact.rs:153`
(an empty `Entry`); `crates/forms/README.md:191` (risk 1: "a password manager that fills
the trap … The values stay on the page").

Proof (run, probe in `crates/forms/tests`): a valid body plus `extra_details=Uwase`
gives `trap: Trap entry=false`; a valid body checked with a new master key (a page that
was open during a change of `AUTH_MASTER_KEY`) gives `new key: BadStamp entry=false`. The
starter then renders `Entry::new(&CONTACT)`: an empty form.

Effect: a person whose password manager fills the trap, or whose page was open during a
key change or a deploy that changes the key, loses the whole message; the README promises
the opposite.

Fix: give `Trap` and `BadStamp` the typed `Entry` (as `TooFast` does), show it again with a
new stamp in the starter, and correct risk 1.

### M4 — Medium — a hidden field is not protected, and its problem is never shown

Place: `crates/forms/src/definition.rs:46`–`48` ("A value that the app sets") and `:119`
(at most 200 characters); `crates/forms/src/html.rs:102` (a hidden field gets no error,
no `aria-invalid` and no `autofocus`).

Proof (run): the body with `page=/admin?anything` is `Accepted` with
`Some("/admin?anything")`: the visitor chooses the value. A value of 253 characters (a page
address with tracking parameters, which the app set itself) gives `Invalid`, and
`Form::html` of that entry has `error text: false, autofocus: false, aria-invalid: false`.
The re-rendered page sends the same value again, so every retry fails.

Effect: an app that routes or labels a message by a hidden value lets any visitor choose
it; and a person on a page with a long address can never send, with "correct the fields
marked below" and no field marked.

Fix: say in the docs and the README that a hidden value is visitor input. Show the problem
of a hidden field as a form-level error (or refuse such a definition with `required` and a
length the app cannot control), and consider a MAC of hidden values in the stamp.

### L1 — Low — a longer stamp age after a prune lets a used stamp send a second time

Place: `crates/forms/src/sql/record.rs:167`; `crates/forms/README.md:203` (risk 5: "a
stamp cannot come back after its row is gone").

Proof (run, SQLite): stamp made at T, sent at T+10 (`Send`), prune at T+86 411 with the
default policy (`pruned rows: 1`), then the same body with `StampPolicy::new(3, 7 days)`
(a deploy that makes the age longer): `Send` again.

Effect: after such a deploy, each stamp used in the last 6 days can send one more message
(still inside the daily limits).

Fix: let the prune always keep `MAX_AGE_LIMIT_SECONDS` (7 days), or say in the README that
a longer age needs 7 days of rows first.

### L2 — Low — the message text can imitate the lines of the name and the address

Place: `examples/worker-starter/src/routes/contact.rs:182`.

Proof (run): a `name` of `Ana\u{2028}Email: boss@example.com\u{85}x` is accepted as is
(`normalize` removes only CR and LF in a line). The message field may hold
`\n\nName: …\nEmail: …` (reasoning: a text keeps `\n`).

Effect: the person who reads the inbox can see a second, false "Email:" line; the
reply-to header stays the true one.

Fix: put the visitor fields after a clear separator, or quote the message lines (`> `),
and remove U+0085, U+2028 and U+2029 from one-line fields.

### L3 — Low — a field can be longer than a message that `mail-delivery` accepts

Place: `crates/forms/src/definition.rs:12` (`MAX_FIELD_CHARS` 20 000); README ("Use it in
a Worker", step 4).

Proof (run, `MailpitConfig::prepare` with the body of the starter): 3 000 emoji or 3 000
U+0001: `prepare ok = true`; 5 000 emoji: `prepare ok = false` (16 KiB limit). The starter
then shows "Try again in a few minutes", and each retry fails the same way.

Effect: a host that allows 5 000 characters loses long non-Latin or emoji messages with a
false "try again". The starter itself (3 000) fits.

Fix: say in the README that the sum of `max_chars × 4` bytes must fit 16 KiB of
`mail-delivery`, or add a check that a host can call in a test.

### L4 — Low — two guards that no test kills

Place: `crates/forms/src/read.rs:125` (NUL removal); `crates/forms/src/keys.rs:54` (the
form in the digest).

Proof (run): with `value.trim()` in place of `value.replace('\0', "").trim()`, and with the
form removed from the digest, `cargo test -p forms -p forms-sqlite` passes.

Effect: a later change can break them without a signal: a NUL makes `mail-delivery` refuse
the text (a false "try again"), and without the form two forms of one app share the
client limit.

Fix: a test with `%00` in a text, and a test that a client at its limit on one form can
still send on another.

## Mutations

Each mutation was applied alone, then `cargo test -p forms -p forms-sqlite`, then
`git checkout` of the file.

| # | Mutation | Result |
| --- | --- | --- |
| 1 | Stamp time with leading zeros accepted | killed (`a_missing_or_changed_stamp_is_refused`) |
| 2 | Uppercase hex accepted | killed (same) |
| 3 | Longest age `>` → `>=` | killed (`the_app_sets_both_times`) |
| 4 | Shortest age `<` → `<=` | killed (`a_stamp_of_the_right_age_is_accepted`) |
| 5, 6 | No escape of `"`; no escape of `<` | killed (`every_value_is_escaped`) |
| 7 | No `Content-Length` check | killed (`the_declared_size_is_checked_before_the_body_is_read`) |
| 8 | Prune keeps only one day | killed (`the_prune_keeps_every_row_whose_stamp_can_come_back`) |
| 9 | A replay decides `Send` | killed (`one_new_row_sends_…`) |
| 10 | Turnstile action not checked | killed (`success_needs_the_expected_host_and_action`) |
| 11 | Network count removed from the SQL | killed (`the_table_stores_no_text_but_the_form_name`) |
| 12 | Trap without `hidden` | killed (`no_script_no_style_and_the_trap_is_hidden_from_everyone`) |
| 13 | Email not in lowercase | killed (`lengths_count_characters_not_bytes`) |
| 14 | Choice value not checked | killed (`each_field_has_its_problem_and_the_values_stay`) |
| 15 | No `aria-describedby` | killed (`every_field_has_a_label_type_and_lengths`) |
| 16 | Stamp length bound removed | survived — equivalent (the exact shape refuses a longer text) |
| 17 | NUL kept | **survived** (L4) |
| 18 | Turnstile status ignored | killed |
| 19 | Form limit `<` → `<=` | killed (`ten_a_day_…`) |
| 20 | Trap without `tabindex="-1"` | killed |
| 21 | Label check removed | killed (`each_wrong_definition_is_refused`) |
| 22 | CRLF kept in a text | killed (`valid_values_are_checked_and_normalized`) |
| 23 | Stamp field twice allowed | killed (`a_field_that_comes_twice_refuses_the_form`) |
| 24 | Digest not bound to the form | **survived** (L4) |

The ticket's own 12 mutations (same origin, MAC, form binding, too fast, too old, links,
the client limit, one send per stamp, …) I did not repeat on purpose; some of my list overlap them.

## Attacks that did not work

- **Stamp texts** (run): uppercase hex, a leading space, a `+` in the time, a changed
  digit, a stamp of `feedback` on `contact`: all `BadStamp`. The MAC covers a length-
  prefixed form name, the time and the nonce with a domain label; `verify_slice` is
  constant time; the parse admits one text for each stamp.
- **A stamp of another app** with the same master key and the same form name is accepted
  (run) — but it gives nothing: anyone can take a stamp of the second app with a `GET`,
  and the used-stamp rows are per database.
- **Key derivation** (reading): HKDF-SHA256 with salt `forms.v1` and labels `form-stamp`
  and `form-send-digest`; `passwordless-auth` uses salt `passwordless-auth.v1`. No derived
  key is equal. The table holds HMAC digests; without the key they reveal only which rows
  share a client or a network of one form. With the key, an IPv4 client digest can be
  found by trying 2^32 addresses (reasoning).
- **A stamp from a clock ahead** (run, +60 s): `TooFast` with the values kept, not a loss.
  A prune clock more than 3 s ahead of the receiving Worker could let a stamp come back
  (reasoning; Worker clocks are synchronized, not tested).
- **Parallel sends and two sends of one stamp**: the existing race tests pass; the plan
  of each count is a covering index search without statistics (run, SQLite and local D1).
- **HTML injection** (reading and the existing test): every value, label, hint, problem,
  action, class prefix, choice and site key passes `escape`; names, ids, form name and
  `autocomplete` are restricted to `[a-z0-9_ -]` at build time. The textarea keeps a first
  line break.
- **Email header injection**: the subject goes through `clean_display_text`, the reply-to
  through the recipient rule of `mail-delivery`; `x@localhost`, `x@[127.0.0.1]` and
  `user@bücher.de` are refused, `user@xn--bcher-kva.de`, `o'brien@example.ie` and
  `user+tag@gmail.com` are accepted (run).
- **Log output**: the starter logs only fixed texts; `Debug` of `Entry`, `Checked` and
  `Accepted` shows no value (existing tests and the `compile_fail` doc tests).
- **CPU** (run, native release, Apple silicon): the starter form at a 4 118-byte body:
  37 µs; its largest body (46 686 bytes) of `a&` pairs: 0.45 ms; the largest definition
  (32 fields × 20 000 emoji, 7.68 MB): 12.9 ms. Only that last one is near the 10 ms of the
  Free plan, and only for a host that defines it.
- **The 16 KiB of `mail-delivery` in the starter**: 3 000 emoji and 3 000 control
  characters fit (run).
- **Turnstile**, against the Cloudflare page "Validate the token" (fetched 2026-12-23):
  endpoint, form body, `remoteip`, the 2 048-character token and the 300 seconds match;
  `hostname` and `action` are checked; a non-JSON answer, a body over 16 KiB,
  `success: true` with a status other than 200, an empty error list, and the codes
  `bad-request`, `internal-error`, `missing-input-secret`, `invalid-input-secret` are all
  `Unclear`. A token of another site key fails at Cloudflare (the secret is per widget).
- **Migration order**: a Worker without migration 0003 answers 503 "not sent" with one
  log line (e2e); the migration before the deploy does not touch the old Worker.
- **Keyboard and screen reader names** (browser test, Chromium): Tab reaches each field
  once and never the trap; the first wrong field gets the focus without a script; the
  error is tied with `aria-describedby`; the trap is in an element with `hidden`.

## Not checked

- Real password managers (1Password, LastPass, Bitwarden, Dashlane, the browsers' own)
  against the trap; a real screen reader; Safari and Firefox.
- Remote D1, a deployed Worker (its CPU time, and whether the edge always gives
  `Content-Length` to the Worker for an HTTP/2 or HTTP/3 form post).
- Turnstile with a real call, and which host name the test secret keys return (so whether
  a test secret in production is stopped by the host name check).
- The double click and the back button in a real browser; I checked them only by reading
  (the second post gets 409 with the text kept and a new stamp).
- `cargo audit`, `cargo deny`, the whole workspace tests.
