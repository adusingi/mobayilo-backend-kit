---
type: Review
title: "Review 20: the network limit, the guarded replace and the confirm page policy (0.3.0)"
description: Independent review of everything since v0.2.0 — the daily mail limit of a network, MIGRATION_0_3, NetworkKey, the guarded api-tokens replace, Referrer-Policy strict-origin, the public display-text functions, the query plans on local D1 with bound values, an upgrade of the 0.2.0 starter, and 25 guard mutations, with a verdict per crate.
generated: { by: "claude-code/claude-opus-5-5", at: "2026-12-22T17:52:00+09:00" }
---

# Review 20: the network limit, the guarded replace and the confirm page policy

Branch `docs/review-20` at `40ff4e9`. Scope: everything since tag `v0.2.0` in `crates/`,
`examples/` and `.github/` (the site is out of scope). I read
[ticket 20](../tickets/20-mail-volume-and-safe-replace.md), then
`git diff v0.2.0 -- crates examples .github`, then the crates as they are now. I wrote
none of this code.

Method: throwaway probe tests in `passwordless-sqlite`, `api-tokens-sqlite`, `rate-limit`
and `mail-delivery` (run with `--nocapture`, then removed); a Node script that runs
`RECORD_SEND` on **local D1 with bound values** through `wrangler`'s `getPlatformProxy`
(wrangler 4.176.2, the version of the starter) and reads `meta.rows_read`; the starter
under `wrangler dev` with only migration 0001 applied; a copy of the 0.2.0 starter
(`git archive v0.2.0`) built against the 0.3.0 crates; the starter browser test in
Chromium 161; a script that applied 25 mutations one at a time and restored each file.
"Run" means that a command gave the output quoted. "Reasoning" means that I did not run
it. Toolchain: rustc 1.99.1. Servers only on ports 8796, 9236, 18030 and 11030; all
stopped at the end.

## Gates

| Command | Result |
| --- | --- |
| `cargo test --workspace` | Pass, 0 failed |
| `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | Pass |
| `cargo fmt --check` | Pass |
| `bash scripts/browser.sh` (starter, Chromium 161.0.8219.4) | 19 of 19 when run alone; see L5 for runs back to back |

I did not run `cargo audit`, `cargo deny`, the wasm32 clippy of CI, `scripts/e2e.sh` or
actionlint.

## Verdict

| Crate | Verdict | Reason |
| --- | --- | --- |
| `passwordless-auth` | **Release after fixes** | The network count holds (every mutation killed, races pass). Fix H1 (two code counts use the app-wide index on D1, an old defect that the 0.3.0 plan test missed), M2 (the CHANGELOG misses a build break of the 0.2.0 starter), and the README text of L2 and L3. |
| `api-tokens` | **Release after fixes** | The guard holds under interleaving, stale pages, a revoke between page and post, and a retry. Fix M3 (the README says that a retried batch fails; it returns no row, and the README then says "nothing was revoked") and L1. |
| `rate-limit` | **Release** | `NetworkKey` is correct for every address form I tried; every mutation killed. |
| `mail-delivery` | **Release** | The new functions are correct at character boundaries, with `max_bytes` 0 and with an empty result. L4 is the old note of review 19c L3, now with a new use. |
| `worker-starter` (example) | **Release after fixes** | Fix M1 (on the old schema every sign-in silently sends nothing) and L5 (the test start-up). The referrer policy is correct, and the browser test fails when it goes back. |
| `passwordless-sqlite`, `api-tokens-sqlite` (examples) | **Release after fixes** | The `passwordless-sqlite` plan test must check the index of each count (H1). |

## Findings

### H1 — High (old since 0.2.0) — on D1 the per-address and per-principal code counts read the app-wide code index

Place: `crates/passwordless-auth/src/sql/sends.rs:25` and `:27` (the two subqueries
`… address_digest = ?2 AND with_code = 1 AND sent_at > ?4 - 86400` and
`… principal_digest = ?6 AND with_code = 1 …`);
`examples/passwordless-sqlite/src/tests/plans.rs:2`.

Proof (run). 100 000 rows of one day in one app, 24 000 of them with a code (the app
ration of 1 000 an hour, full for 24 hours); random digests.

| Engine | Statistics | Plan of the two code counts | One `RECORD_SEND` |
| --- | --- | --- | --- |
| SQLite 3.54.1 (sqlx, bound values) | none | `SEARCH … USING INDEX passwordless_sends_codes (app=? AND with_code=? AND sent_at>?)`, twice | 22 ms |
| SQLite 3.54.1 (sqlx, bound values) | `ANALYZE` | `passwordless_sends_address`, `passwordless_sends_principal` | 0.8 ms |
| local D1 (`getPlatformProxy`, `.bind(...)`) | none | `passwordless_sends_codes`, twice | `rows_read` **49 735**, 11 ms |
| local D1 (`getPlatformProxy`, `.bind(...)`) | `PRAGMA optimize` | address and principal indexes | `rows_read` **1 745**, 0 ms |

The two indexes tie without statistics (two equalities and one range each), and SQLite
takes the codes index. D1 does not run `ANALYZE` itself: its documentation says to run
`PRAGMA optimize` after an index is created, and no migration of the starter does it.
The codes index is not covering for these counts, so each of its 24 000 entries is a row
read. The two subqueries were already in 0.2.0 (`git show v0.2.0:…/sends.rs`, two
matches). The new test of 0.3.0 did not find it: its million rows all have
`with_code = 0`, so the codes range is empty, and it checks only "no `SCAN`".

Effect: while the code ration is in use (risk 2: about 480 clients a day), each sign-in
email reads about 50 000 D1 rows. On the Workers Free plan (5 million rows read a day)
about 100 sends use the daily read limit of the whole database, and then every D1 query
of the app fails until the next day. On a paid plan it is about 28 times the reads and
latency of each send.

Fix (checked with the probe): write `+with_code = 1` in those two subqueries only. The
unary `+` stops the use of the codes index for that term; the plan then uses the address
and the principal indexes without statistics too. The app-wide count (subquery 3) keeps
the codes index. In `plans.rs`, put rows with `with_code = 1` in the data and assert the
index name of each of the nine counts, with and without `ANALYZE`. Also say in the
README that a host may run `PRAGMA optimize` after the migrations.

### M1 — Medium — a Worker of 0.3.0 on a database of 0.2.0 shows "check your email" and sends nothing, with no log line

Place: `examples/worker-starter/src/routes/issue.rs:90`;
`crates/passwordless-auth/CHANGELOG.md:44`.

Proof (run). Local D1 with only `migrations/0001_passwordless_auth.sql` applied
(`wrangler d1 execute --local --file`), the 0.3.0 starter under `wrangler dev`, then
`POST /sign-in` with `Origin` and `Sec-Fetch-Site: same-origin` and
`email=a@example.com`:

```text
HTTP/1.1 303 See Other
Location: /sign-in/code
mails in Mailpit: 0
error lines in the Worker log: 0
```

`RECORD_SEND` fails with "no such column", `decide(Err)` gives
`SendRefusal::LimiterFailed`, and the route maps every refusal to the neutral redirect.

Effect: when the Worker is deployed before the migration (or the migration is forgotten,
see M2), nobody can sign in, every user sees "we sent you an email", and the operator
sees no error anywhere. It fails closed, but silently.

Fix: in the starter, log one line without values on `SendRefusal::LimiterFailed`
("send limit: storage failed"), and show the 503 page "Email unavailable, try again" for
it. A limiter failure does not depend on the address, so this shows nothing about
an account. Write in the CHANGELOG what a wrong order looks like.

The other order works (reasoning): the 0.2.0 `RECORD_SEND` names its seven columns, so
on the migrated table it writes `network_digest = NULL`, and those rows count for no
network. During a gradual deployment the sends of the old version are not in the
network count; the CHANGELOG says only "keeps working".

### M2 — Medium — the CHANGELOG misses a build break of every copy of the 0.2.0 starter, and its two rules conflict there

Place: `crates/passwordless-auth/CHANGELOG.md:44-55`; in the 0.2.0 starter
`src/store.rs:18` and the header of `migrations/0001_passwordless_auth.sql`.

Proof (run). `git archive v0.2.0 examples/worker-starter`, the four path dependencies
set to the 0.3.0 crates, `cargo check --target wasm32-unknown-unknown`:

```text
error[E0063]: missing field `network_digest` in initializer of `SendSubject<'_>`
error[E0080]: evaluation panicked: assertion failed: ends_with(MIGRATION, sql::SCHEMA)
  --> src/store.rs:18:38
```

Then I did the CHANGELOG steps 1, 2 and 4 (added `0002` = `MIGRATION_0_3`,
`NetworkKey` and `network_digest`, `strict-origin` in the header and the meta). The
build still fails with the second error. The CHANGELOG has no step for it. The 0.2.0
file `0001` says "Do not edit by hand. The Worker build fails when this file stops
ending with SCHEMA", and the CHANGELOG says "Do not change the migration of 0.2.0".

Effect: a host that copied the 0.2.0 starter cannot build. The quickest way to make
the build pass is to put the new `SCHEMA` in `0001`. D1 does not run `0001` again on a
deployed database, so the column never comes, and the host gets M1. On a new database
the same change makes `0002` fail with "duplicate column".

Fix: a CHANGELOG step for the starter: "replace `MIGRATION_MATCHES_SCHEMA` in
`src/store.rs` with the check of `0002` against `sql::MIGRATION_0_3` (as the 0.3.0
starter does); change only the comment of `0001`, never its SQL".

### M3 — Medium — a retried replace returns no row without an error, and the README then says that nothing was revoked

Place: `crates/api-tokens/README.md:95-97` and `:86-88`;
`crates/api-tokens/CHANGELOG.md:35`; `crates/api-tokens/src/sql/create.rs:26`.

Proof (run, `api-tokens-sqlite`, two connections to one file). One active key (`old`),
then `Replace { newest_seen: Some(old.id) }`, and the same batch run a second time (a
retry after a lost reply):

```text
first run: rows of result 0 = 1, rows of the LAST result = 0
retry of the same batch: is_err = false, rows of result 0 = Some(0)
old key active = false, new key active = true
AtMost(1): first rows 1, retry is_err = false, retry rows Some(0)
```

The README says: "A retry of the same batch does not help: if the first one was stored,
the unique digest makes the retry fail". That is false for `Replace`: the insert has no
row to insert, so the unique digest never acts. It is also false for `AtMost` when the
limit was reached by the first run. The retry gives "no row", and for that the README
and the CHANGELOG step 3 say "the keys changed since the page was shown; nothing was
stored or revoked. Show the list again".

Effect: a host that retries once, as many D1 wrappers do, tells the owner that nothing
changed. But the owner's old key is revoked, so their integrations stop, and the new key
is active, but nobody has its text. The list shows the new key, so the owner can recover.

Fix: correct the README text. A retry of the same batch gives no row and no error. After
an unknown outcome, "no row" means "maybe stored and the older keys maybe revoked". Then
show the list with the text "Your keys may have changed", never "nothing changed". Write
the same in the doc comment of `INSERT_REPLACING_TOKEN`.

### L1 — Low — a host that still reads the last result, as in 0.2.0, sees "no row" after a replace that stored and revoked

Place: `crates/api-tokens/src/sql/create.rs:74-83`; `crates/api-tokens/CHANGELOG.md:34`.

Proof (run): see the first line of the M3 output: the last result of the replace batch
has 0 rows, also when it stored. The change of `CreateMode::Replace` to a struct variant
breaks the build where the mode is made, but not where the results are read, which is
often another function.

Effect: such a host never shows the new key and revokes the old one. The owner has no
usable key until the next replace. The CHANGELOG step 2 names it, so this is Low.

Fix: give the crate a reader, for example `sql::created_id(rows_of_each_result)`, that
reads result 0 for both modes, and use it in the README. Or add `RETURNING id` to
`REVOKE_REPLACED_TOKENS` with a new name, so that code reading the last result gets an
error.

### L2 — Low — risk 11 says "one client", the network count costs four, and risk 2 is out of date

Place: `crates/passwordless-auth/README.md:276-289` and `:239-245`.

Proof (run, `passwordless-sqlite`): one client `client:2001:db8:1:1::/64` of the
network `network:2001:db8:1::/48` asks 20 emails each hour for 24 hours (new addresses):

```text
one /64 client in 24 hours sent 50; another client of the /48 then gets Code
```

The title "One client can stop the sign-in emails of its whole network" is wrong. The
body is right: it takes 4 /64 clients in 5 hours or 20 in one hour. Also, "a client …
learns how many sign-in emails the network caused … at the cost of up to 200 requests"
is wrong: one client sends at most 50 a day, so it learns the count only when the count
is 150 or more. Risk 2 still says "One IPv6 /48 gives 65 536 clients". Since 0.3.0 one
/48 gives at most 200 code emails a day, so keeping the ration used up now takes at least
120 networks.

I checked the other numbers: 4 · 10 an hour gives 200 in 5 hours; 20 · 10 gives 200 in
one hour; 65 536 · 50 = 3 276 800 ("3.3 million", risk 4); one IPv4 address stops at its
client limit of 50 (`ClientKey` and `NetworkKey` keep the same IPv4 text). I found no way
to block another network than one's own (the network is the network of the requester,
and the email form refuses a cross-site `POST`).

Effect: a host reads the cost of the blocking as lower than it is, and the cost of risk 2
as lower too.

Fix: title "An attacker with four /64 clients of one /48 can stop …". Write the
inference of the count as 150 to 200. Add the network bound to risk 2.

### L3 — Low — there is no documented way to say "no network", and the obvious one blocks the whole app

Place: `crates/passwordless-auth/src/sql/sends.rs` (`SendSubject::network_digest`);
`crates/passwordless-auth/README.md:228-230`.

Proof (run, the existing test): `the_default_network_limit_refuses_the_201st_email_of_a_day`
puts 25 clients on one network digest and sends exactly 200. A host that has no client
address (a native app, a proxy without a trusted header) must still bind 32 bytes. With a
constant, for example `limit_subject(app, "network", "none")`, the whole app gets 200
sign-in emails a day. The test helper `ask` of `passwordless-sqlite` passes the client
as the network, and that works as "no network": the network count then equals the client
count (at most 50), below 200.

Effect: a host that follows only the README and has no network gives every user one shared
limit of 200 emails a day. 200 requests stop the sign-in of every user.

Fix: say in the README and the CHANGELOG: "No network: pass the client digest as
`network_digest`". Or make the field `Option` and bind a value that no row matches.

### L4 — Low — `clean_display_text` keeps invisible characters, and the README now uses it for typed names (19c L3)

Place: `crates/mail-delivery/src/display.rs:55-69`; `crates/mail-delivery/README.md`
(the example with `typed`).

Proof (run): `is_display_text` is true, and `clean_display_text(t, 100)` keeps the text,
for `"\u{3164}"` (Hangul filler: the result is non-empty but shows as blank),
`"\u{115F}\u{1160}"`, `"Bank\u{E0041}\u{E0042}"` (tag characters), `"A\u{206A}B"`,
`"A\u{FFF9}B"` and `"\u{2800}"`. It is correct at the edges: `("aé", 2)` gives `"a"`,
`max_bytes` 0 gives `""`, a text of only refused characters gives `""`, and
`("ab cd", 3)` gives `"ab"`. The module says that the rule is a list.

Effect: a user types a product name of only U+3164, and that name becomes the sender
name. The README example accepts it because it is not empty, so mail clients show a
blank sender. Review 19c rated this as a host setting. The README now uses the function
for text that users type, so the effect is new.

Fix: refuse the Hangul fillers (U+115F, U+1160, U+3164, U+FFA0), U+206A to U+206F,
U+FFF9 to U+FFFB and the tags U+E0000 to U+E007F. Or, in the README example, also refuse
a result with no visible letter.

### L5 — Low — two runs of the starter tests back to back: every second one fails

Place: `examples/worker-starter/scripts/serve.sh:23` (`cleanup`) and `:40`
(`start_mailpit`).

Proof (run): four runs of `scripts/browser.sh` one after the other, on the review ports:

```text
run 1 exit 0
run 2 exit 1   FAIL email form POST: expected '303 /sign-in/code', got '503'
  mailpit.log: listen tcp 127.0.0.1:11030: bind: address already in use
run 3 exit 0
run 4 exit 1   (the same)
```

Right after a run, `lsof` still showed the old Mailpit listening on 18030 and 11030.
`cleanup` sends the signal and returns without a wait. `start_mailpit` does not check
that Mailpit started.

Effect: `npm run e2e && npm run browser` (the same default ports) fails one time in two.
CI runs only `browser.sh` in its job, so CI does not see it.

Fix: in `cleanup`, `wait` for each process group; in `start_mailpit`, poll
`$MAILPIT/livez` (or the API) and stop with the log when Mailpit exits.

## Mutations

25 mutations, one at a time, each file restored and checked with `git diff --quiet`.
24 were killed; the tests that failed are in brackets.

- `RECORD_SEND`: the network count removed (`network::*`, `migration::old_rows_…`);
  `< ?15` to `<= ?15`; `network_digest` written as `NULL`; the window of 86 400 s to
  3 600 s; the bound limit fixed at 200 (unit test of the binding).
- `with_network_per_day(0)` accepted (`the_default_network_limit_is_200_…`).
- `NetworkKey`: /48 to /64; the IPv4-mapped branch removed; prefix `network:` to
  `client:`; `network:unknown` to `client:unknown`; the mask off by one bit.
- `INSERT_REPLACING_TOKEN`: guard removed; `max(id)` to `count(*)`; `revoked_at IS NULL`
  removed from the guard. `REVOKE_REPLACED_TOKENS`: `id <` to `id <>`; it revokes also
  without the new row. `None` bound as -1 instead of 0.
- `mail-delivery`: isolates allowed; U+2028 allowed; no filter in `clean_display_text`;
  no `trim_end` after the cut.
- Starter: `<meta name="referrer">` back to `no-referrer` with the header still
  `strict-origin` gives `FAIL email form POST: expected '303 /sign-in/code', got '403'`.
  The header back to `no-referrer` gives `FAIL start page Referrer-Policy`.

Survived: `revoked_at IS NULL` removed from the subquery of `REVOKE_REPLACED_TOKENS`. It
is equivalent (reasoning). The subquery finds the new row of this batch. Its
`revoked_at` matters only in a retry after the new key was revoked, and then no active
key with a lower id exists: the first run revoked them, and `AUTOINCREMENT` gives every
later key (also an import) a higher id.

## Attacks that did not work

- **More than the network limit.** Two connections at the same time (the existing race
  test, 25 rounds) and my probes: the count is in the `WHERE` of one `INSERT`, so D1
  units cannot interleave inside it. A retried issue batch inserts a second row, which is
  stricter. A replay of a request is a new send and counts. Pruning deletes
  `sent_at < now - 86400`, and the count reads `sent_at > now - 86400`, so no counted
  row is deleted. A clock that goes back keeps the "future" rows in the window (stricter).
  `NULL` rows of 0.2.0 match no network, as the CHANGELOG says.
- **Address forms** (`NetworkKey`, run): `2001:DB8:1:ffff::1` and
  `2001:0db8:0001:0000::` both give `network:2001:db8:1::/48`; `::ffff:203.0.113.7` and
  `::ffff:cb00:7107` give `network:203.0.113.7`; a zone, a space, brackets and
  `203.0.113.007` give `network:unknown`. `::203.0.113.7` and `64:ff9b::…` put all
  embedded IPv4 addresses into one /48. `CF-Connecting-IP` does not carry such addresses
  from the Internet, and `ClientKey` does the same since 0.2.0.
- **An older limit became weaker**: no. The diff of `RECORD_SEND` only adds a column and
  one count; the `LinkOnly` binding of `?11` and `?13` is unchanged.
- **What the refusal shows**: the same `LimitReached` and the same starter redirect for
  every limit. Only the client of a network can learn its count (L2).
- **The guarded replace**: interleaved replaces of one page (25 rounds, existing test, and
  the mutations); a key revoked between page and post (refused); a key made or imported
  between page and post (a higher id, refused); a `newest_seen` that a user changes, or
  that belongs to another principal or app, matches only when it is this principal's
  newest active id, so the user can only refuse their own request; `Some(0)` is refused by
  `check::id`. The ids cannot repeat: `api_tokens.id` is `INTEGER PRIMARY KEY
  AUTOINCREMENT` in 0.2.0 and 0.3.0. After a stored replace no older key stays active,
  and no newer key is revoked (existing retry test). I found no path that leaves an old
  key active after a page said "replaced". The only path to "no usable key" is M3 or L1.
- **Referrer and tokens**: every answer of the sign-in paths goes through `http::page` or
  `http::redirect` (both set `strict-origin` and a CSP with `default-src 'none'`), also
  the 400, 403, 503 and 500 pages of `lib.rs`. The pages load no asset. The 303 after the
  confirm `POST` goes to `/account`, and the link token is only in the body of that
  `POST`. Only a failure before `routes::handle` (`env.d1("DB")?`) or a panic gives the
  runtime's own error answer (reasoning). Browsers then use
  `strict-origin-when-cross-origin`, which sends only the origin to another site.
- **Old Worker on the migrated schema**: works (M1, last paragraph).

## Not checked

- D1 in the cloud: H1 is proven on local D1 and SQLite 3.54.1. I did not check the
  SQLite version or the planner of remote D1.
- Cloudflare Pseudo IPv4 "Overwrite Headers": the documentation says that
  `CF-Connecting-IP` then holds a Class E address "hashed from the original IPv6
  address". If that address is a hash of the full address, both the /64 client and the
  /48 network stop working, and the original is in `CF-Connecting-IPv6`. Unproven: I did
  not find whether the setting acts on a Worker, and I did not test it.
- Mobile networks that give a new /64 of the same /48 at each reconnect (that would make
  L2's four clients cheap): unproven.
- Firefox and Safari; a deployed Worker; `scripts/e2e.sh`; `cargo audit`, `cargo deny`,
  the wasm32 clippy of CI; the email of the sign-in flow in real mail clients.
